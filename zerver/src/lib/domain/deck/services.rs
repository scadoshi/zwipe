use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Debug;
use std::iter;

use chrono::Utc;
use chrono_tz::Tz;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::{CardCriteria, CardQuery};
use zwipe_core::domain::card::search_card::commander_eligibility;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::requests::clear_deck_suppressions::ClearDeckSuppressions;
use zwipe_core::domain::deck::requests::clone_deck::CloneDeck;
use zwipe_core::domain::deck::requests::commander_maybeboard::CommanderMaybeboardCard;
use zwipe_core::domain::deck::requests::create_deck_card::CreateDeckCard;
use zwipe_core::domain::deck::requests::create_deck_profile::CreateDeckProfile;
use zwipe_core::domain::deck::requests::delete_deck::DeleteDeck;
use zwipe_core::domain::deck::requests::delete_deck_card::DeleteDeckCard;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::domain::deck::requests::get_deck_profiles::GetDeckProfiles;
use zwipe_core::domain::deck::requests::import_deck_cards::{
    ImportDeckCards, ImportDeckCardsResult, ImportLine, ImportedCard, UnresolvedCard,
};
use zwipe_core::domain::deck::requests::skip_deck_card::SkipDeckCard;
use zwipe_core::domain::deck::requests::update_deck_card::UpdateDeckCard;
use zwipe_core::domain::deck::requests::update_deck_profile::UpdateDeckProfile;
use zwipe_core::domain::deck::{Board, Deck, DeckCard, DeckEntry, ImportMode, Quantity};
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::contracts::suggestions::{RankedBy, STAPLE_MIN_DECKS};

use crate::domain::card::models::synergy::SynergyPayload;
use crate::domain::card::ports::{CardRepository, DeckServeContext};
use crate::domain::card::requests::get_scryfall_data::ScryfallDataIds;
use crate::domain::card::services::universes_beyond_setting;
use crate::domain::deck::models::deck::activity::{self, Activity, HardPass};
use crate::domain::deck::models::deck::clear_deck_suppressions::ClearDeckSuppressionsError;
use crate::domain::deck::models::deck::clone_deck::CloneDeckError;
use crate::domain::deck::models::deck::commander_deal::{
    CommanderDeal, CommanderDealPage, DealSignal,
};
use crate::domain::deck::models::deck::commander_maybeboard::CommanderMaybeboardError;
use crate::domain::deck::models::deck::commander_suggestions::{
    self, ColorAffinity, CommanderDismissal, CommanderSuggestion, CommanderSuggestions,
    CommanderSuggestionsError, DeckTagProfile, MAX_PER_COLOR_IDENTITY, MAX_PROFILED_DECKS,
    PlayStyleSummary, ProfiledDeck, SCORED_POOL, ScoredCommander, Staple,
};
use crate::domain::deck::models::deck::create_deck_profile::CreateDeckProfileError;
use crate::domain::deck::models::deck::delete_deck::DeleteDeckError;
use crate::domain::deck::models::deck::get_deck::GetDeckError;
use crate::domain::deck::models::deck::get_deck_profile::GetDeckProfileError;
use crate::domain::deck::models::deck::get_deck_tokens::GetDeckTokensError;
use crate::domain::deck::models::deck::home::{self, Home, LastAdded, MostUsed};
use crate::domain::deck::models::deck::import_archidekt::{
    ArchidektDeck, OpenSlots, ProfileFill, ResolvedCommander,
};
use crate::domain::deck::models::deck::role_lifts::{self, SWIPE_WINDOW, Shortfalls};
use crate::domain::deck::models::deck::search_deck_cards::{DeckCardServe, SearchDeckCardsError};
use crate::domain::deck::models::deck::share_deck::{
    GetSharedDeckError, ShareDeckError, SharedDeck,
};
use crate::domain::deck::models::deck::skip_deck_card::SkipDeckCardError;
use crate::domain::deck::models::deck::update_deck_profile::UpdateDeckProfileError;
use crate::domain::deck::models::deck_card::create_deck_card::CreateDeckCardError;
use crate::domain::deck::models::deck_card::delete_deck_card::DeleteDeckCardError;
use crate::domain::deck::models::deck_card::import_deck_cards::{
    Accents, CardsByName, CheapestPrintings, ImportDeckCardsError, ImportRow, NamedPrintings,
    RowPrinting,
};
use crate::domain::deck::models::deck_card::update_deck_card::UpdateDeckCardError;
use crate::domain::deck::ports::{DeckRepository, DeckService};
use crate::domain::deck::{
    MAX_CARDS_PER_DECK, MAX_COMMANDER_MAYBEBOARD, MAX_DECKS_PER_USER,
    UNVERIFIED_MAX_CARDS_PER_DECK, UNVERIFIED_MAX_DECKS_PER_USER,
};

/// The synergy payload's top this-many cards join the deck's own cards in its
/// tag profile, so a deck with few cards still has a profile to rank by.
const PROFILE_SYNERGY_CARDS: usize = 15;

/// Deck service implementation handling deck building and card management operations.
///
/// This service coordinates:
/// - **Deck profiles**: Create, read, update, delete deck metadata (name, format, etc.)
/// - **Deck cards**: Add, update, remove cards from decks with quantity tracking
/// - **Authorization**: Enforces deck ownership checks (user can only access their own decks)
/// - **Card data**: Fetches Scryfall card data for complete deck views
///
/// # Authorization Pattern
/// All deck operations verify that the requesting user owns the deck before
/// allowing modifications. `GetDeckProfileError::Forbidden` is returned if
/// the user ID doesn't match the deck's owner.
#[derive(Debug, Clone)]
pub struct Service<DR, CR> {
    deck_repo: DR,
    card_repo: CR,
}

impl<DR, CR> Service<DR, CR>
where
    DR: DeckRepository,
    CR: CardRepository,
{
    /// Creates a new deck service with the provided repositories.
    pub fn new(deck_repo: DR, card_repo: CR) -> Self {
        Self {
            deck_repo,
            card_repo,
        }
    }

    /// The printings an import lands for lines that name none it can use, for the oracle id
    /// and marked finish of each in `wanted`. Every card's nonfoil pick is fetched, and a foil
    /// or etched one only for the cards marked with it. A card with no priced normal printing
    /// has no nonfoil pick, and one with no normal printing sold in foil or etched has no pick
    /// there.
    async fn fetch_cheapest(
        &self,
        wanted: &[(Uuid, Option<CardFinish>)],
    ) -> Result<CheapestPrintings, ImportDeckCardsError> {
        let mut cheapest = CheapestPrintings::default();
        for finish in CardFinish::ALL {
            let oracle_ids: Vec<Uuid> = wanted
                .iter()
                .filter(|(_, mark)| finish == CardFinish::Nonfoil || *mark == Some(finish))
                .map(|(oracle_id, _)| *oracle_id)
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            let printings = self
                .card_repo
                .fetch_cheapest_printings(&oracle_ids, finish)
                .await
                .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
            for pick in printings {
                if let Some(oracle_id) = pick.printing.oracle_id {
                    cheapest.insert(oracle_id, finish, pick);
                }
            }
        }
        Ok(cheapest)
    }

    /// The printings the import's lines name with `(SET) number`, for the
    /// cards each line's name can mean (`matched`, one entry per line).
    async fn fetch_named_printings(
        &self,
        lines: &[ImportLine],
        matched: &[&[&Card]],
    ) -> Result<NamedPrintings, ImportDeckCardsError> {
        let mut oracle_ids: Vec<Uuid> = Vec::new();
        let mut set_codes: Vec<String> = Vec::new();
        for (line, cards) in lines.iter().zip(matched) {
            let Some(named) = line.printing.as_ref() else {
                continue;
            };
            oracle_ids.extend(cards.iter().filter_map(|c| c.scryfall_data.oracle_id));
            set_codes.push(named.set_code.clone());
        }
        let mut printings = NamedPrintings::default();
        if oracle_ids.is_empty() {
            return Ok(printings);
        }
        oracle_ids.sort_unstable();
        oracle_ids.dedup();
        set_codes.sort_unstable();
        set_codes.dedup();
        let rows = self
            .card_repo
            .fetch_printings_in_sets(&oracle_ids, &set_codes)
            .await
            .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
        for row in rows {
            if let Some(oracle_id) = row.oracle_id {
                printings.insert(oracle_id, &row.set, row.id, row.collector_number);
            }
        }
        Ok(printings)
    }

    /// The user's staples with their cards: every mainboard row ranked by
    /// [`commander_suggestions::rank_staples`], then the chosen printings in
    /// one batched fetch. A printing the fetch misses drops its staple.
    async fn fetch_staples(&self, user_id: Uuid) -> Result<Vec<Staple>, CommanderSuggestionsError> {
        let mainboard = self.deck_repo.fetch_mainboard_cards(user_id).await?;
        let counts = commander_suggestions::rank_staples(&mainboard);
        if counts.is_empty() {
            return Ok(vec![]);
        }
        let ids: ScryfallDataIds = counts.iter().map(|c| c.scryfall_data_id).collect();
        let mut cards: HashMap<Uuid, Card> = self
            .card_repo
            .fetch_cards(&ids)
            .await
            .map_err(|e| CommanderSuggestionsError::Database(e.into()))?
            .into_iter()
            .map(|card| (card.scryfall_data.id, card))
            .collect();
        Ok(counts
            .into_iter()
            .filter_map(|count| {
                let card = cards.remove(&count.scryfall_data_id)?;
                Some(Staple {
                    card,
                    decks: count.decks,
                    deck_ids: count.deck_ids,
                })
            })
            .collect())
    }

    /// How hard what `profile`'s deck is short on pulls, and which roles today's swipes in it lean toward, in
    /// `zone`'s day. A read that fails counts as nothing to steer by.
    async fn role_lifts(
        &self,
        request: &GetDeckProfile,
        profile: &DeckProfile,
        zone: Option<Tz>,
    ) -> (Shortfalls, BTreeMap<String, f64>) {
        let shortfalls = match self.deck_repo.fetch_board_counts(request).await {
            Ok(counts) => role_lifts::shortfalls(profile, &counts),
            Err(e) => {
                tracing::warn!(
                    "board counts failed, ranking without what the deck is short on: {e}"
                );
                Shortfalls::default()
            }
        };
        let leans = match self
            .deck_repo
            .fetch_deck_swipes(request, SWIPE_WINDOW)
            .await
        {
            Ok(swipes) => role_lifts::leans(swipes, Utc::now(), zone, &shortfalls),
            Err(e) => {
                tracing::warn!("deck swipes failed, ranking without them: {e}");
                BTreeMap::new()
            }
        };
        (role_lifts::pulls(profile, &shortfalls), leans)
    }

    /// The set names a user's Universes Beyond exceptions let through when their setting hides
    /// those cards, or `None` when it doesn't (or the read fails), for the commander suggestions
    /// and deal, which are swipe suggestions.
    async fn universes_beyond_exceptions(&self, user_id: Uuid) -> Option<Vec<String>> {
        let (exclude, exceptions) = universes_beyond_setting(
            &self.card_repo,
            Some(user_id),
            UniversesBeyond::FollowSetting,
        )
        .await;
        exclude.then_some(exceptions)
    }

    /// Each of `decks`' tag profile, the first [`MAX_PROFILED_DECKS`] profiled and the rest
    /// `None`, and the card role of every slug across them. Every shared tag a suggestion gives is
    /// one of these slugs, so its role comes from here; the summary's role counts cover tags
    /// beyond the ones it shows.
    async fn profile_decks(
        &self,
        decks: &[ProfiledDeck],
    ) -> Result<(Vec<Option<DeckTagProfile>>, HashMap<String, String>), CommanderSuggestionsError>
    {
        if decks.is_empty() {
            return Ok((Vec::new(), HashMap::new()));
        }
        let profile_oracle_ids: Vec<Vec<Uuid>> = decks
            .iter()
            .take(MAX_PROFILED_DECKS)
            .map(ProfiledDeck::profile_oracle_ids)
            .collect();
        let mut profiles: Vec<Option<DeckTagProfile>> = self
            .card_repo
            .deck_tag_profiles(&profile_oracle_ids)
            .await
            .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        profiles.resize(decks.len(), None);
        let slugs: Vec<String> = profiles
            .iter()
            .flatten()
            .filter_map(|profile| profile.weights.as_object())
            .flat_map(|weights| weights.keys().cloned())
            .collect::<HashSet<String>>()
            .into_iter()
            .collect();
        let tag_roles = self.card_repo.tag_roles(&slugs).await?;
        Ok((profiles, tag_roles))
    }

    /// `scored` as suggestions, in its order: each commander's printing, its shared tags with their
    /// roles from `tag_roles`, and the colors the user's decks use, most-used first. The printing
    /// is the one a card search with `criteria` shows, or the current one without. A commander the
    /// printing fetch misses is dropped.
    async fn hydrate_suggestions(
        &self,
        scored: Vec<ScoredCommander>,
        color_decks: &HashMap<String, u32>,
        tag_roles: &HashMap<String, String>,
        criteria: Option<&CardCriteria>,
    ) -> Result<Vec<CommanderSuggestion>, CommanderSuggestionsError> {
        let scored_oracle_ids: Vec<Uuid> = scored.iter().map(|s| s.oracle_id).collect();
        let cards = match criteria {
            Some(criteria) => self
                .card_repo
                .fetch_matching_printings(&scored_oracle_ids, criteria)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?,
            None => self
                .card_repo
                .fetch_latest_cards_by_oracle_ids(&scored_oracle_ids)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?,
        };
        let mut cards_by_oracle: HashMap<Uuid, Card> = cards
            .into_iter()
            .filter_map(|card| card.scryfall_data.oracle_id.map(|oid| (oid, card)))
            .collect();

        // Hydration is unordered, so the scored order is re-imposed here.
        Ok(scored
            .into_iter()
            .filter_map(|scored| {
                let card = cards_by_oracle.remove(&scored.oracle_id)?;
                let mut colors: Vec<ColorAffinity> = card
                    .scryfall_data
                    .color_identity
                    .to_short_names()
                    .into_iter()
                    .filter_map(|color| {
                        let decks = *color_decks.get(&color)?;
                        (decks > 0).then_some(ColorAffinity { color, decks })
                    })
                    .collect();
                colors.sort_by_key(|color| std::cmp::Reverse(color.decks));
                Some(CommanderSuggestion {
                    card,
                    tags: commander_suggestions::shared_tags(scored.tag_slugs, tag_roles),
                    colors,
                })
            })
            .collect())
    }
}

impl<DR, CR> DeckService for Service<DR, CR>
where
    DR: DeckRepository,
    CR: CardRepository,
{
    // == create ==
    async fn create_deck_profile(
        &self,
        request: &CreateDeckProfile,
    ) -> Result<DeckProfile, CreateDeckProfileError> {
        let deck_limit = if request.email_verified {
            MAX_DECKS_PER_USER
        } else {
            UNVERIFIED_MAX_DECKS_PER_USER
        };
        self.deck_repo
            .create_deck_profile(request, deck_limit)
            .await
    }

    async fn create_deck_card(
        &self,
        request: &CreateDeckCard,
    ) -> Result<DeckCard, CreateDeckCardError> {
        let deck_profile = self.fetch_deck_profile(&request.into()).await?;

        // One batch fetch resolves the card's own oracle_id and the command
        // zone's. The client's oracle_id is ignored: trusting it would let a
        // forged one slip the commander or a second singleton past the checks.
        let command_zone = [
            deck_profile.commander_id,
            deck_profile.partner_commander_id,
            deck_profile.background_id,
            deck_profile.signature_spell_id,
        ];
        let ids: ScryfallDataIds = command_zone
            .into_iter()
            .flatten()
            .chain([request.scryfall_data_id])
            .collect();
        let printings = self
            .card_repo
            .fetch_multiple_scryfall_data(&ids)
            .await
            .map_err(|e| CreateDeckCardError::Database(e.into()))?;
        let oracle_of = |id: Uuid| {
            printings
                .iter()
                .find(|sd| sd.id == id)
                .and_then(|sd| sd.oracle_id)
        };
        let oracle_id =
            oracle_of(request.scryfall_data_id).ok_or(CreateDeckCardError::UnknownCard)?;
        if command_zone
            .into_iter()
            .flatten()
            .filter_map(oracle_of)
            .any(|cz| cz == oracle_id)
        {
            return Err(CreateDeckCardError::IsCommander);
        }
        // A restored star stays only on the mainboard and never from the
        // future; the repo checks the three-star cap under the deck lock.
        let mvp_at = request
            .mvp_at
            .filter(|at| request.board == Board::Deck && *at <= Utc::now());
        let request = CreateDeckCard {
            oracle_id,
            mvp_at,
            ..request.clone()
        };
        // The limit VALUE is policy and stays here; the count + check runs
        // inside the repo's transaction (under the deck row lock) so two
        // concurrent adds can't both pass the check.
        let card_limit = if request.email_verified {
            MAX_CARDS_PER_DECK
        } else {
            UNVERIFIED_MAX_CARDS_PER_DECK
        };
        self.deck_repo.create_deck_card(&request, card_limit).await
    }

    // == get ==
    async fn fetch_deck_profile(
        &self,
        request: &GetDeckProfile,
    ) -> Result<DeckProfile, GetDeckProfileError> {
        let deck_profile = self.deck_repo.fetch_deck_profile(request).await?;
        if request.user_id != deck_profile.user_id {
            return Err(GetDeckProfileError::Forbidden);
        }
        Ok(deck_profile)
    }

    async fn fetch_deck_profiles(
        &self,
        request: &GetDeckProfiles,
    ) -> Result<Vec<DeckProfile>, GetDeckProfileError> {
        self.deck_repo.fetch_deck_profiles(request).await
    }

    async fn fetch_deck(&self, request: &GetDeckProfile) -> Result<Deck, GetDeckError> {
        let deck_profile = self.deck_repo.fetch_deck_profile(request).await?;
        let deck_cards = self.deck_repo.fetch_deck_cards(request).await?;
        let scryfall_data_ids = ScryfallDataIds::from(deck_cards.as_slice());
        let cards = self.card_repo.fetch_cards(&scryfall_data_ids).await?;

        let mut deck_card_map: HashMap<Uuid, DeckCard> = deck_cards
            .into_iter()
            .map(|dc| (dc.scryfall_data_id, dc))
            .collect();

        let entries: Vec<DeckEntry> = cards
            .into_iter()
            .filter_map(|card| {
                deck_card_map
                    .remove(&card.scryfall_data.id)
                    .map(|deck_card| DeckEntry { card, deck_card })
            })
            .collect();

        // Fetch all command zone cards (single batch query) so validate_deck
        // can compare by oracle_id rather than printing-specific scryfall_data_id.
        let cz_ids: ScryfallDataIds = [
            deck_profile.commander_id,
            deck_profile.partner_commander_id,
            deck_profile.background_id,
            deck_profile.signature_spell_id,
        ]
        .into_iter()
        .flatten()
        .collect();

        let cz_cards: HashMap<Uuid, Card> = if cz_ids.is_empty() {
            HashMap::new()
        } else {
            self.card_repo
                .fetch_cards(&cz_ids)
                .await?
                .into_iter()
                .map(|c| (c.scryfall_data.id, c))
                .collect()
        };

        let commander_card = deck_profile
            .commander_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let partner_card = deck_profile
            .partner_commander_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let background_card = deck_profile
            .background_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let spell_card = deck_profile
            .signature_spell_id
            .and_then(|id| cz_cards.get(&id).cloned());

        let command_zone = zwipe_core::domain::deck::validate_deck::DeckCommandZone {
            commander: commander_card.as_ref(),
            partner_commander: partner_card.as_ref(),
            background: background_card.as_ref(),
            signature_spell: spell_card.as_ref(),
        };
        let warnings = zwipe_core::domain::deck::validate_deck::validate_deck(
            &deck_profile,
            &entries,
            &command_zone,
        );
        // Carry the command-zone cards to the client so it can fold them into
        // price and card-count calcs (they live on the profile, not in entries).
        let command_zone_cards = command_zone.cards();
        let deck =
            Deck::new(deck_profile, entries, warnings).with_command_zone_cards(command_zone_cards);
        Ok(deck)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one search's steps in order: exclusions, the synergy map, then the query"
    )]
    async fn search_deck_cards(
        &self,
        request: &GetDeckProfile,
        filter: &CardQuery,
        universes_beyond: UniversesBeyond,
        zone: Option<Tz>,
    ) -> Result<DeckCardServe, SearchDeckCardsError> {
        let deck_profile = self.deck_repo.fetch_deck_profile(request).await?;
        if request.user_id != deck_profile.user_id {
            return Err(GetDeckProfileError::Forbidden.into());
        }

        // Deck search always serves from the top. The swipe pile drains its
        // own pool (every swipe skips the card or puts it on a board, and
        // both drop it from the next query), so an offset would jump past
        // ranked cards nobody has seen. Quick add only ever wants the top
        // matches. Older clients still send a growing offset; it is ignored.
        let filter = &filter.clone().with_offset(0);

        // Exclude everything already in the deck: all boards by oracle_id,
        // plus profile slots (printing ids resolved to oracle, mirroring the
        // importers' slot exclusion).
        let deck_cards = self
            .deck_repo
            .fetch_deck_cards(request)
            .await
            .map_err(|e| SearchDeckCardsError::Database(e.into()))?;
        let mut exclude_oracle_ids: std::collections::HashSet<Uuid> =
            deck_cards.iter().map(|dc| dc.oracle_id).collect();

        let slot_scryfall_ids: ScryfallDataIds = [
            deck_profile.commander_id,
            deck_profile.partner_commander_id,
            deck_profile.background_id,
            deck_profile.signature_spell_id,
        ]
        .into_iter()
        .flatten()
        .collect();
        if !slot_scryfall_ids.is_empty() {
            exclude_oracle_ids.extend(
                self.card_repo
                    .fetch_multiple_scryfall_data(&slot_scryfall_ids)
                    .await
                    .map_err(|e| SearchDeckCardsError::Database(e.into()))?
                    .into_iter()
                    .filter_map(|sd| sd.oracle_id),
            );
        }
        let exclude_oracle_ids: Vec<Uuid> = exclude_oracle_ids.into_iter().collect();

        // The synergy score map is needed in two cases: as the membership set
        // when Synergy is ON, or as the default ordering when no explicit sort is
        // set. A missing/unparseable signal degrades to the filter's own
        // semantics (full pool), which is also the cold-cache fallback for ON.
        let synergy_only = filter.synergy();
        let score_map: Option<HashMap<String, f64>> = match deck_profile.commander_id {
            Some(commander_id) if synergy_only || filter.sort().is_none() => self
                .card_repo
                .commander_synergy_payload(commander_id)
                .await?
                .and_then(|payload| match serde_json::from_value::<SynergyPayload>(payload) {
                    Ok(parsed) => Some(parsed.into_scores()).filter(|scores| !scores.is_empty()),
                    Err(e) => {
                        tracing::warn!(%commander_id, "synergy payload failed to parse, serving unordered: {e}");
                        None
                    }
                }),
            _ => None,
        };
        let synergy_scores: Option<serde_json::Value> = score_map
            .as_ref()
            .and_then(|scores| serde_json::to_value(scores).ok());

        // The deck's tag profile ranks cards outside the synergy payload (the
        // related-card tiers). It draws on the deck's own cards and the
        // payload's strongest cards, so a brand-new deck has one too. A failed
        // read degrades to popularity-only ranking rather than failing the
        // serve.
        let neighbor_weights: Option<serde_json::Value> = match &score_map {
            Some(scores) => {
                let mut ranked: Vec<(&String, &f64)> = scores.iter().collect();
                ranked.sort_by(|a, b| b.1.total_cmp(a.1));
                let top_names: Vec<String> = ranked
                    .into_iter()
                    .take(PROFILE_SYNERGY_CARDS)
                    .map(|(name, _)| name.clone())
                    .collect();
                self.card_repo
                    .deck_tag_profile(&exclude_oracle_ids, &top_names)
                    .await
                    .unwrap_or_else(|e| {
                        tracing::warn!(
                            "deck tag profile failed, ranking related cards by popularity: {e}"
                        );
                        None
                    })
            }
            None => None,
        };

        // Oracle-tag-aware ordering (Phase 4): the deck's explicitly selected
        // otags lift matching cards within the synergy serve. Ladder v1 is just
        // the selected set: empty leaves ordering byte-identical (a future rung
        // could fall back to the commander's own otags, but commander decks are
        // already synergy-ordered, so it buys little).
        let deck_oracle_tags = &deck_profile.oracle_tags;

        // MVP steering (deck-MVPs phase 3): the roles of this deck's mainboard
        // MVPs lift like-kinded cards within the synergy serve. A deck with no
        // MVPs returns an empty set and orders exactly as before. Failing to
        // read them must not fail the serve, so a repo error degrades to no
        // steering rather than an error response.
        let mvp_card_roles = self
            .deck_repo
            .fetch_mvp_card_roles(request)
            .await
            .unwrap_or_default();

        // What the deck is short on, and which roles today's swipes in it lean toward. Both only
        // reorder the default serve, so any other search skips the reads, and a failed read
        // drops its term rather than the page.
        let (shortfalls, role_leans) = if synergy_scores.is_some() && filter.sort().is_none() {
            self.role_lifts(request, &deck_profile, zone).await
        } else {
            (Shortfalls::default(), BTreeMap::new())
        };

        // Universes Beyond setting: Add's pile follows the user's stored setting; Quick add asks
        // to show every card.
        let (exclude_universes_beyond, universes_beyond_exception_set_names) =
            universes_beyond_setting(&self.card_repo, Some(request.user_id), universes_beyond)
                .await;

        let context = DeckServeContext {
            deck_id: Some(deck_profile.id),
            exclude_oracle_ids: &exclude_oracle_ids,
            synergy_scores: synergy_scores.as_ref(),
            synergy_only,
            neighbor_weights: neighbor_weights.as_ref(),
            deck_oracle_tags,
            mvp_card_roles: &mvp_card_roles,
            shortfalls: Some(&shortfalls),
            role_leans: Some(&role_leans),
            exclude_universes_beyond,
            universes_beyond_exception_set_names,
            ..Default::default()
        };
        let mut cards = self
            .card_repo
            .search_cards_deck_aware(filter, context.clone())
            .await?;

        // Synergy ON ran short of a full page: the pool is spent, so the rest
        // of the page continues with related cards (the same serve without
        // the membership fence, minus this page's cards). Only under the
        // default ordering: an explicit sort over unrelated cards would lead
        // with whatever sorts first, not with what fits the deck.
        let mut related_from = None;
        let limit = usize::try_from(filter.limit()).unwrap_or(usize::MAX);
        if synergy_only
            && synergy_scores.is_some()
            && filter.sort().is_none()
            && cards.len() < limit
        {
            let mut exclude_more = exclude_oracle_ids.clone();
            exclude_more.extend(cards.iter().filter_map(|c| c.scryfall_data.oracle_id));
            let related = self
                .card_repo
                .search_cards_deck_aware(
                    filter,
                    DeckServeContext {
                        exclude_oracle_ids: &exclude_more,
                        synergy_only: false,
                        ..context
                    },
                )
                .await?;
            if !related.is_empty() {
                related_from = Some(cards.len());
                // The guard above keeps cards.len() below limit.
                cards.extend(related.into_iter().take(limit.saturating_sub(cards.len())));
            }
        }

        // Synergy was requested but the commander's cache wasn't available (cold
        // / still computing), so the search fell back to the full pool. Surfaced
        // to the client so it can show a "warming up" hint.
        let synergy_warming =
            synergy_only && deck_profile.commander_id.is_some() && synergy_scores.is_none();
        Ok(DeckCardServe {
            cards,
            synergy_warming,
            related_from,
        })
    }

    async fn fetch_deck_tokens(
        &self,
        request: &GetDeckProfile,
    ) -> Result<Vec<Card>, GetDeckTokensError> {
        let deck = self.fetch_deck(request).await?;

        let token_ids: ScryfallDataIds = deck
            .entries
            .iter()
            .filter_map(|e| e.card.scryfall_data.all_parts.as_ref())
            .flat_map(|parts| parts.iter())
            .filter(|rc| rc.component == "token")
            .map(|rc| rc.id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        if token_ids.is_empty() {
            return Ok(Vec::new());
        }

        let tokens = self.card_repo.fetch_cards(&token_ids).await?;
        Ok(tokens)
    }

    // == update ==
    async fn update_deck_profile(
        &self,
        request: &UpdateDeckProfile,
    ) -> Result<DeckProfile, UpdateDeckProfileError> {
        let get_deck = GetDeckProfile::from(request);
        let _deck_profile = self.fetch_deck_profile(&get_deck).await?;
        self.deck_repo.update_deck_profile(request).await
    }

    async fn update_deck_card(
        &self,
        request: &UpdateDeckCard,
        email_verified: bool,
    ) -> Result<DeckCard, UpdateDeckCardError> {
        let _deck_profile = self.fetch_deck_profile(&request.into()).await?;
        let card_limit = if email_verified {
            MAX_CARDS_PER_DECK
        } else {
            UNVERIFIED_MAX_CARDS_PER_DECK
        };
        self.deck_repo
            .update_deck_card(request, card_limit, email_verified)
            .await
    }

    // == delete ==
    async fn delete_deck(&self, request: &DeleteDeck) -> Result<(), DeleteDeckError> {
        self.deck_repo.delete_deck(request).await
    }

    async fn delete_deck_card(&self, request: &DeleteDeckCard) -> Result<(), DeleteDeckCardError> {
        let _deck_profile = self.fetch_deck_profile(&request.into()).await?;
        self.deck_repo.delete_deck_card(request).await
    }

    async fn clear_deck_suppressions(
        &self,
        request: &ClearDeckSuppressions,
    ) -> Result<u64, ClearDeckSuppressionsError> {
        self.deck_repo.clear_deck_suppressions(request).await
    }

    async fn skip_deck_card(&self, request: &SkipDeckCard) -> Result<(), SkipDeckCardError> {
        self.deck_repo.skip_deck_card(request).await
    }

    async fn unskip_deck_card(&self, request: &SkipDeckCard) -> Result<(), SkipDeckCardError> {
        self.deck_repo.unskip_deck_card(request).await
    }

    async fn fetch_commander_maybeboard(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<Card>, CommanderMaybeboardError> {
        let oracle_ids = self
            .deck_repo
            .fetch_commander_maybeboard_oracle_ids(user_id)
            .await?;
        let cards = self
            .card_repo
            .fetch_latest_cards_by_oracle_ids(&oracle_ids)
            .await
            .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        // Re-impose save order (newest first): ANY($1) hydration is
        // unordered, and an entry whose card vanished from serving drops out.
        let mut by_oracle: HashMap<Uuid, Card> = cards
            .into_iter()
            .filter_map(|card| card.scryfall_data.oracle_id.map(|oid| (oid, card)))
            .collect();
        Ok(oracle_ids
            .iter()
            .filter_map(|oid| by_oracle.remove(oid))
            .collect())
    }

    async fn add_commander_maybeboard_card(
        &self,
        request: &CommanderMaybeboardCard,
    ) -> Result<(), CommanderMaybeboardError> {
        // The cap VALUE is policy and stays here; the check runs inside the
        // repo's transaction (under the user row lock).
        self.deck_repo
            .add_commander_maybeboard_card(request, MAX_COMMANDER_MAYBEBOARD)
            .await
    }

    async fn remove_commander_maybeboard_card(
        &self,
        request: &CommanderMaybeboardCard,
    ) -> Result<(), CommanderMaybeboardError> {
        self.deck_repo
            .remove_commander_maybeboard_card(request)
            .await
    }

    async fn clear_commander_maybeboard(
        &self,
        user_id: Uuid,
    ) -> Result<u64, CommanderMaybeboardError> {
        self.deck_repo.clear_commander_maybeboard(user_id).await
    }

    async fn commander_suggestions(
        &self,
        user_id: Uuid,
        limit: u32,
    ) -> Result<CommanderSuggestions, CommanderSuggestionsError> {
        let decks = self.deck_repo.fetch_profiled_decks(user_id).await?;
        let deck_count = u32::try_from(decks.len()).unwrap_or(u32::MAX);
        if decks.is_empty() {
            return Ok(CommanderSuggestions {
                suggestions: vec![],
                deck_count,
                profile: None,
            });
        }

        // One profile per deck (its commander, if any, plus its mainboard),
        // so a candidate is scored on how well it fits the user's closest deck
        // rather than an average of all of them. Decks past the most recent
        // MAX_PROFILED_DECKS carry only their colors. All the profiles come
        // from one query on one connection.
        let (profiles, tag_roles) = self.profile_decks(&decks).await?;
        let mut profile = commander_suggestions::summarize_profile(&decks, &profiles, &tag_roles);
        if let Some(profile) = profile.as_mut()
            && deck_count >= STAPLE_MIN_DECKS
        {
            profile.staples = self.fetch_staples(user_id).await?;
        }
        let deck_profiles = deck_profiles_json(&decks, &profiles);
        let color_decks = color_decks(&decks);

        let mut exclude_oracle_ids = self
            .deck_repo
            .fetch_command_zone_oracle_ids(user_id)
            .await?;
        exclude_oracle_ids.extend(
            self.deck_repo
                .fetch_commander_maybeboard_oracle_ids(user_id)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?,
        );

        // Suggestions are swipe suggestions, so the Universes Beyond setting applies.
        let universes_beyond_exceptions = self.universes_beyond_exceptions(user_id).await;

        // The whole pool is scored and capped before the limit applies, so a
        // short list still has candidates of other identities to move up.
        let scored = self
            .card_repo
            .score_commander_suggestions(
                user_id,
                &deck_profiles,
                &exclude_oracle_ids,
                universes_beyond_exceptions.as_deref(),
                SCORED_POOL,
            )
            .await?;
        let mut scored =
            commander_suggestions::cap_color_identities(scored, MAX_PER_COLOR_IDENTITY);
        scored.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        let suggestions = self
            .hydrate_suggestions(scored, &color_decks, &tag_roles, None)
            .await?;

        Ok(CommanderSuggestions {
            suggestions,
            deck_count,
            profile,
        })
    }

    async fn deal_commanders(
        &self,
        user_id: Uuid,
        deal: CommanderDeal,
    ) -> Result<CommanderDealPage, CommanderSuggestionsError> {
        let decks = self.deck_repo.fetch_profiled_decks(user_id).await?;
        let (profiles, tag_roles) = self.profile_decks(&decks).await?;
        let maybeboard = self
            .deck_repo
            .fetch_commander_maybeboard_oracle_ids(user_id)
            .await
            .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;

        let mut exclude = self
            .deck_repo
            .fetch_command_zone_oracle_ids(user_id)
            .await?;
        if !deal.keep_maybeboard {
            exclude.extend(maybeboard.iter().copied());
        }
        exclude.extend(deal.exclude.iter().copied());

        let deck_profiled = profiles.iter().flatten().any(|profile| {
            profile
                .weights
                .as_object()
                .is_some_and(|weights| !weights.is_empty())
        });
        let ranked_by = if deck_profiled
            || self
                .card_repo
                .any_commander_tag_profile(&maybeboard)
                .await?
        {
            RankedBy::Playstyle
        } else {
            RankedBy::Popularity
        };

        let signal = DealSignal {
            user_id,
            decks: deck_profiles_json(&decks, &profiles),
            maybeboard,
            exclude,
            universes_beyond_exceptions: self.universes_beyond_exceptions(user_id).await,
        };
        let scored = self.card_repo.score_commander_deal(&deal, &signal).await?;
        let suggestions = self
            .hydrate_suggestions(
                scored,
                &color_decks(&decks),
                &tag_roles,
                deal.filter.as_ref().map(CardQuery::criteria),
            )
            .await?;
        Ok(CommanderDealPage {
            suggestions,
            ranked_by,
        })
    }

    async fn play_style_summary(
        &self,
        user_id: Uuid,
    ) -> Result<PlayStyleSummary, CommanderSuggestionsError> {
        let decks = self.deck_repo.fetch_profiled_decks(user_id).await?;
        Ok(commander_suggestions::summarize_play_style(&decks))
    }

    async fn activity(
        &self,
        user_id: Uuid,
        zone: Option<Tz>,
    ) -> Result<Activity, CommanderSuggestionsError> {
        let counts = self.deck_repo.fetch_activity_counts(user_id, zone).await?;
        let oracle_ids: Vec<Uuid> = counts.passes.iter().map(|p| p.oracle_id).collect();
        let mut cards: HashMap<Uuid, Card> = if oracle_ids.is_empty() {
            HashMap::new()
        } else {
            self.card_repo
                .fetch_latest_cards_by_oracle_ids(&oracle_ids)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?
                .into_iter()
                .filter_map(|card| Some((card.scryfall_data.oracle_id?, card)))
                .collect()
        };
        let passes = counts
            .passes
            .into_iter()
            .filter_map(|pass| {
                let card = cards.remove(&pass.oracle_id)?;
                Some(HardPass {
                    card,
                    skipped: pass.skipped,
                    commanders: pass.commanders,
                })
            })
            .collect();
        Ok(Activity {
            through: counts.through,
            days: counts.days,
            outcomes: counts.outcomes,
            roles: activity::rank_roles(counts.roles),
            tags: activity::rank_tags(counts.tags),
            passes,
        })
    }

    async fn home(
        &self,
        user_id: Uuid,
        zone: Option<Tz>,
    ) -> Result<Home, CommanderSuggestionsError> {
        let counts = self.deck_repo.fetch_home_counts(user_id, zone).await?;
        let mainboard = self.deck_repo.fetch_mainboard_cards(user_id).await?;
        let most_used = commander_suggestions::rank_staples(&mainboard)
            .into_iter()
            .next();
        let ids: ScryfallDataIds = most_used
            .iter()
            .map(|staple| staple.scryfall_data_id)
            .chain(counts.last_added.iter().map(|row| row.scryfall_data_id))
            .collect();
        let cards: HashMap<Uuid, Card> = if most_used.is_none() && counts.last_added.is_none() {
            HashMap::new()
        } else {
            self.card_repo
                .fetch_cards(&ids)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?
                .into_iter()
                .map(|card| (card.scryfall_data.id, card))
                .collect()
        };
        // Both parts can name one printing, so each takes its own copy.
        let most_used = most_used.and_then(|staple| {
            Some(MostUsed {
                card: cards.get(&staple.scryfall_data_id)?.clone(),
                decks: staple.decks,
                of_decks: home::mainboard_decks(&mainboard),
            })
        });
        let last_added = counts.last_added.and_then(|row| {
            Some(LastAdded {
                card: cards.get(&row.scryfall_data_id)?.clone(),
                deck_id: row.deck_id,
                deck_name: row.deck_name,
                added_at: row.added_at,
            })
        });
        Ok(Home {
            through: counts.through,
            week: counts.week,
            most_used,
            last_added,
        })
    }

    async fn dismiss_commander(
        &self,
        request: &CommanderDismissal,
    ) -> Result<(), CommanderSuggestionsError> {
        self.deck_repo.dismiss_commander(request).await
    }

    async fn undismiss_commander(
        &self,
        request: &CommanderDismissal,
    ) -> Result<(), CommanderSuggestionsError> {
        self.deck_repo.undismiss_commander(request).await
    }

    async fn clear_commander_dismissals(
        &self,
        user_id: Uuid,
    ) -> Result<u64, CommanderSuggestionsError> {
        self.deck_repo.clear_commander_dismissals(user_id).await
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one import in order: resolve names, classify lines, then write"
    )]
    async fn import_deck_cards(
        &self,
        request: &ImportDeckCards,
    ) -> Result<ImportDeckCardsResult, ImportDeckCardsError> {
        // Auth check
        let get_deck = GetDeckProfile::new(request.user_id, request.deck_id);
        let deck_profile = self.fetch_deck_profile(&get_deck).await?;
        // Collect unique lowercased card names
        let names: Vec<String> = request
            .lines
            .iter()
            .flat_map(|l| iter::once(&l.card_name).chain(&l.other_name))
            .map(|name| name.to_lowercase())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        // Resolve names (single batch query)
        let cards = self
            .card_repo
            .find_cards_by_exact_names(&names, Accents::Kept)
            .await
            .map_err(|e| ImportDeckCardsError::Database(e.into()))?;

        let by_name = CardsByName::new(&cards, Accents::Kept);

        // A line whose names all found nothing is looked up again without its accents.
        let missed: Vec<String> = request
            .lines
            .iter()
            .map(|line| iter::once(&line.card_name).chain(&line.other_name))
            .filter(|names| names.clone().all(|name| by_name.find(name).is_empty()))
            .flatten()
            .cloned()
            .collect();
        let unaccented_cards = self
            .card_repo
            .find_cards_by_exact_names(&missed, Accents::Folded)
            .await
            .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
        let by_unaccented_name = CardsByName::new(&unaccented_cards, Accents::Folded);

        // Resolve oracle_ids for additional cards (commander, partner, background, signature spell)
        // so we can skip them by oracle_id rather than scryfall_data_id (which is printing-specific).
        let additional_scryfall_ids: ScryfallDataIds = [
            deck_profile.commander_id,
            deck_profile.partner_commander_id,
            deck_profile.background_id,
            deck_profile.signature_spell_id,
        ]
        .into_iter()
        .flatten()
        .collect();
        let additional_oracle_ids: std::collections::HashSet<Uuid> =
            if additional_scryfall_ids.is_empty() {
                std::collections::HashSet::new()
            } else {
                self.card_repo
                    .fetch_multiple_scryfall_data(&additional_scryfall_ids)
                    .await
                    .map_err(|e| ImportDeckCardsError::Database(e.into()))?
                    .into_iter()
                    .filter_map(|sd| sd.oracle_id)
                    .collect()
            };

        // Resolve each line to the cards its name can mean, then the printings
        // its `(SET) number` could name, in one batch.
        let matched: Vec<&[&Card]> = request
            .lines
            .iter()
            .map(|line| {
                [&by_name, &by_unaccented_name]
                    .into_iter()
                    .flat_map(|index| {
                        iter::once(&line.card_name)
                            .chain(&line.other_name)
                            .map(|name| index.find(name))
                    })
                    .find(|cards| !cards.is_empty())
                    .unwrap_or_default()
            })
            .collect();
        let printings = self.fetch_named_printings(&request.lines, &matched).await?;
        // A line that names no printing, or names one the card lacks, lands the
        // one `CheapestPrintings::pick` gives for the finish it marks.
        let wanted: Vec<(Uuid, Option<CardFinish>)> = request
            .lines
            .iter()
            .zip(&matched)
            .flat_map(|(line, cards)| {
                cards
                    .iter()
                    .filter_map(|card| Some((card.scryfall_data.oracle_id?, line.finish)))
            })
            .collect();
        let cheapest = self.fetch_cheapest(&wanted).await?;

        // Classify lines, deduplicating by oracle_id (summing quantities).
        let mut unresolved: Vec<UnresolvedCard> = request.rejected.clone();
        let mut insert_map: HashMap<Uuid, (ImportRow, String)> = HashMap::new();

        for (line, matched) in request.lines.iter().zip(matched) {
            if let Some(&first) = matched.first() {
                // The printing the line names decides between cards that share its
                // name; a line that names none lands the first.
                let oracle_ids: Vec<Uuid> = matched
                    .iter()
                    .filter_map(|card| card.scryfall_data.oracle_id)
                    .collect();
                let picked = line
                    .printing
                    .as_ref()
                    .and_then(|named| printings.pick_among(&oracle_ids, named));
                let card = picked
                    .and_then(|(oracle_id, _)| {
                        matched
                            .iter()
                            .copied()
                            .find(|card| card.scryfall_data.oracle_id == Some(oracle_id))
                    })
                    .unwrap_or(first);
                let Some(oracle_id) = card.scryfall_data.oracle_id else {
                    unresolved.push(UnresolvedCard {
                        name: line.card_name.clone(),
                        reason: "missing oracle id".to_string(),
                    });
                    continue;
                };
                // Skip additional cards (commander, partner, background, signature spell)
                if additional_oracle_ids.contains(&oracle_id) {
                    continue;
                }
                let (scryfall_data_id, printing) = picked.map_or_else(
                    || {
                        let default = cheapest.pick(oracle_id, line.finish, &card.scryfall_data);
                        (default, RowPrinting::Default)
                    },
                    |(_, id)| (id, RowPrinting::Named),
                );
                let (row, _) = insert_map.entry(oracle_id).or_insert_with(|| {
                    (
                        ImportRow {
                            scryfall_data_id,
                            oracle_id,
                            quantity: 0,
                            board: line.board,
                            printing,
                            finish: line.finish,
                        },
                        card.scryfall_data.name.clone(),
                    )
                });
                match row.quantity.checked_add(line.quantity) {
                    Some(sum) => row.quantity = sum,
                    None => unresolved.push(UnresolvedCard {
                        name: line.card_name.clone(),
                        reason: "quantity too large".to_string(),
                    }),
                }
            } else {
                unresolved.push(UnresolvedCard {
                    name: line.card_name.clone(),
                    reason: "not found".to_string(),
                });
            }
        }

        // A card whose lines come to more than a card may hold stays out, named in the
        // unresolved list.
        let mut over_cap: Vec<String> = Vec::new();
        insert_map.retain(|_, (row, name)| {
            let fits = row.quantity <= Quantity::MAX;
            if !fits {
                over_cap.push(name.clone());
            }
            fits
        });
        unresolved.extend(too_large(over_cap));

        let batch: Vec<ImportRow> = insert_map.values().map(|(row, _)| row.clone()).collect();

        // Ownership, the card-limit check, the upsert, and the replace-mode
        // reconcile all run atomically in the repo (one tx under a deck row
        // lock). The limit VALUE is policy and stays here.
        let card_limit = if request.email_verified {
            MAX_CARDS_PER_DECK
        } else {
            UNVERIFIED_MAX_CARDS_PER_DECK
        };
        let _deck_cards = self
            .deck_repo
            .apply_import_batch(
                request.user_id,
                request.deck_id,
                request.mode,
                &batch,
                card_limit,
                request.email_verified,
            )
            .await?;

        // Build imported list from insert_map, sorted by name so the result
        // doesn't follow HashMap order.
        let mut imported: Vec<ImportedCard> = insert_map
            .into_values()
            .map(|(row, name)| ImportedCard {
                name,
                quantity: row.quantity,
            })
            .collect();
        imported.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(ImportDeckCardsResult {
            imported,
            unresolved,
            ..ImportDeckCardsResult::default()
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one import in order: resolve ids, fall back to names, classify, then write"
    )]
    async fn import_archidekt_deck(
        &self,
        user_id: Uuid,
        deck_id: Uuid,
        deck: &ArchidektDeck,
        board: Board,
        email_verified: bool,
        mode: ImportMode,
    ) -> Result<ImportDeckCardsResult, ImportDeckCardsError> {
        use std::collections::HashSet;

        let cards = &deck.cards;

        // Auth check
        let get_deck = GetDeckProfile::new(user_id, deck_id);
        let deck_profile = self.fetch_deck_profile(&get_deck).await?;

        // Resolve oracle_ids for additional cards (commander, partner,
        // background, signature spell) so imported copies of them are skipped,
        // matching import_deck_cards.
        let additional_scryfall_ids: ScryfallDataIds = [
            deck_profile.commander_id,
            deck_profile.partner_commander_id,
            deck_profile.background_id,
            deck_profile.signature_spell_id,
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut additional_oracle_ids: HashSet<Uuid> = if additional_scryfall_ids.is_empty() {
            HashSet::new()
        } else {
            self.card_repo
                .fetch_multiple_scryfall_data(&additional_scryfall_ids)
                .await
                .map_err(|e| ImportDeckCardsError::Database(e.into()))?
                .into_iter()
                .filter_map(|sd| sd.oracle_id)
                .collect()
        };

        // Resolve every printing by Scryfall id in one batch. A row may exist
        // but carry a null oracle_id (reversible Secret Lair printings do); those
        // can't be deck cards (deck_cards.oracle_id is NOT NULL), so they fall
        // through to the name fallback below.
        let all_ids: ScryfallDataIds = cards
            .iter()
            .chain(&deck.commanders)
            .map(|c| c.scryfall_id)
            .collect();
        let resolved = self
            .card_repo
            .fetch_multiple_scryfall_data(&all_ids)
            .await
            .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
        let oracle_by_id: HashMap<Uuid, Uuid> = resolved
            .iter()
            .filter_map(|sd| sd.oracle_id.map(|oracle| (sd.id, oracle)))
            .collect();

        // For anything the id lookup couldn't resolve, fall back to the card
        // name → the printing a pasted list lands, from `CheapestPrintings::pick`
        // (recovers reversible/Secret Lair printings, swapping the fancy printing
        // for a standard one with a valid oracle_id).
        let fallback_names: Vec<String> = cards
            .iter()
            .chain(&deck.commanders)
            .filter(|c| !oracle_by_id.contains_key(&c.scryfall_id) && !c.name.is_empty())
            .map(|c| c.name.to_lowercase())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let name_matches = if fallback_names.is_empty() {
            Vec::new()
        } else {
            self.card_repo
                .find_cards_by_exact_names(&fallback_names, Accents::Kept)
                .await
                .map_err(|e| ImportDeckCardsError::Database(e.into()))?
        };
        // Cards that share a name come best first and the last entry stays, so the
        // rows go in backwards.
        let by_name: HashMap<String, (&ScryfallData, Uuid)> = name_matches
            .iter()
            .rev()
            .filter_map(|c| {
                c.scryfall_data.oracle_id.map(|oracle| {
                    let name = c.scryfall_data.name.to_lowercase();
                    (name, (&c.scryfall_data, oracle))
                })
            })
            .collect();
        // The deck stores no finish for a commander, so its mark picks nothing.
        let wanted: Vec<(Uuid, Option<CardFinish>)> = cards
            .iter()
            .map(|c| (c, c.finish))
            .chain(deck.commanders.iter().map(|c| (c, None)))
            .filter(|(c, _)| !oracle_by_id.contains_key(&c.scryfall_id))
            .filter_map(|(c, mark)| {
                let (_, oracle) = by_name.get(&c.name.to_lowercase())?;
                Some((*oracle, mark))
            })
            .collect();
        let cheapest = self.fetch_cheapest(&wanted).await?;
        let find_by_name = |name: &str, mark: Option<CardFinish>| {
            let &(default, oracle) = by_name.get(&name.to_lowercase())?;
            Some((cheapest.pick(oracle, mark, default), oracle))
        };

        // The deck's empty format and commander slots take Archidekt's. The
        // commanders' copies in the card list are skipped, as an existing
        // commander's are.
        let type_lines: HashMap<Uuid, &str> = resolved
            .iter()
            .chain(name_matches.iter().map(|c| &c.scryfall_data))
            .filter_map(|sd| Some((sd.oracle_id?, sd.type_line.as_deref()?)))
            .collect();
        let commanders: Vec<ResolvedCommander> = deck
            .commanders
            .iter()
            .filter_map(|c| {
                let (scryfall_id, oracle_id) = oracle_by_id
                    .get(&c.scryfall_id)
                    .map(|&oracle| (c.scryfall_id, oracle))
                    .or_else(|| find_by_name(&c.name, None))?;
                Some(ResolvedCommander {
                    scryfall_id,
                    oracle_id,
                    name: c.name.clone(),
                    is_background: type_lines
                        .get(&oracle_id)
                        .is_some_and(|t| commander_eligibility::is_background_type_line(t)),
                })
            })
            .collect();
        let fill = ProfileFill::plan(OpenSlots::from(&deck_profile), deck.format, &commanders);
        additional_oracle_ids.extend(
            [&fill.commander, &fill.partner, &fill.background]
                .into_iter()
                .flatten()
                .map(|c| c.oracle_id),
        );

        // Classify each card, deduplicating by oracle_id (summing quantities).
        let mut unresolved: Vec<UnresolvedCard> = Vec::new();
        let mut insert_map: HashMap<Uuid, (Uuid, i32, String, Option<CardFinish>)> = HashMap::new();

        for card in cards {
            // Prefer the exact printing the deck used; fall back to name.
            let resolved = oracle_by_id
                .get(&card.scryfall_id)
                .map(|&oracle| (card.scryfall_id, oracle))
                .or_else(|| find_by_name(&card.name, card.finish));
            let Some((scryfall_id, oracle_id)) = resolved else {
                unresolved.push(UnresolvedCard {
                    name: if card.name.is_empty() {
                        card.scryfall_id.to_string()
                    } else {
                        card.name.clone()
                    },
                    reason: "card not found in card database".to_string(),
                });
                continue;
            };
            // Skip additional cards (commander, partner, background, signature spell)
            if additional_oracle_ids.contains(&oracle_id) {
                continue;
            }
            let entry = insert_map
                .entry(oracle_id)
                .or_insert_with(|| (scryfall_id, 0, card.name.clone(), card.finish));
            // A sum that hits the ceiling is past the cap below, which lists the card.
            entry.1 = entry.1.saturating_add(card.quantity);
        }

        // A card past what a card may hold stays out, named in the unresolved list.
        let mut over_cap: Vec<String> = Vec::new();
        insert_map.retain(|_, (_, qty, name, _)| {
            let fits = *qty <= Quantity::MAX;
            if !fits {
                over_cap.push(name.clone());
            }
            fits
        });
        unresolved.extend(too_large(over_cap));

        // A card resolved by its Archidekt id carries the deck's printing; one
        // that fell back to its name carries the printing a pasted list lands.
        let batch: Vec<ImportRow> = insert_map
            .iter()
            .map(|(oracle_id, (sid, qty, _, finish))| ImportRow {
                scryfall_data_id: *sid,
                oracle_id: *oracle_id,
                quantity: *qty,
                board,
                printing: if oracle_by_id.contains_key(sid) {
                    RowPrinting::Named
                } else {
                    RowPrinting::Default
                },
                finish: *finish,
            })
            .collect();

        // Ownership, the card-limit check, the upsert, and the replace-mode
        // reconcile all run atomically in the repo (one tx under a deck row
        // lock). An empty batch (bad URL, nothing resolved) never wipes a
        // board: the repo returns before any write. The limit VALUE is policy
        // and stays here.
        let card_limit = if email_verified {
            MAX_CARDS_PER_DECK
        } else {
            UNVERIFIED_MAX_CARDS_PER_DECK
        };
        self.deck_repo
            .apply_import_batch(user_id, deck_id, mode, &batch, card_limit, email_verified)
            .await?;

        let mut imported: Vec<ImportedCard> = insert_map
            .into_values()
            .map(|(_, qty, name, _)| ImportedCard {
                name,
                quantity: qty,
            })
            .collect();
        imported.sort_by(|a, b| a.name.cmp(&b.name));

        if !fill.is_empty() {
            let request = UpdateDeckProfile::builder(deck_id, user_id)
                .format(fill.format.as_ref().map(|f| Some(f.to_legality_key())))
                .commander_id(fill.commander.as_ref().map(|c| Some(c.scryfall_id)))
                .partner_commander_id(fill.partner.as_ref().map(|c| Some(c.scryfall_id)))
                .background_id(fill.background.as_ref().map(|c| Some(c.scryfall_id)))
                .build()
                .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
            self.deck_repo
                .update_deck_profile(&request)
                .await
                .map_err(|e| ImportDeckCardsError::Database(e.into()))?;
        }

        Ok(ImportDeckCardsResult {
            imported,
            unresolved,
            format_set: fill.format,
            commanders_set: fill.card_names(),
        })
    }

    // == clone ==
    async fn clone_deck(&self, request: &CloneDeck) -> Result<Uuid, CloneDeckError> {
        // 1. Verify the source exists and is owned by the caller. fetch_deck_profile
        //    on the repo already enforces ownership (returns Forbidden on mismatch)
        //    and existence (returns NotFound).
        let get_req = GetDeckProfile::new(request.user_id, request.source_deck_id);
        if let Err(e) = self.deck_repo.fetch_deck_profile(&get_req).await {
            return Err(match e {
                GetDeckProfileError::NotFound => CloneDeckError::SourceNotFound,
                GetDeckProfileError::Forbidden => CloneDeckError::Forbidden,
                other @ (GetDeckProfileError::Database(_)
                | GetDeckProfileError::DeckProfileFromDb(_)) => CloneDeckError::GetSource(other),
            });
        }

        // 2. The repo copies in one transaction and enforces the deck-count
        //    limit there, under the user's row lock.
        let deck_limit = if request.email_verified {
            MAX_DECKS_PER_USER
        } else {
            UNVERIFIED_MAX_DECKS_PER_USER
        };
        self.deck_repo.clone_deck(request, deck_limit).await
    }

    // == share ==
    async fn share_deck(&self, request: &GetDeckProfile) -> Result<Uuid, ShareDeckError> {
        self.fetch_deck_profile(request)
            .await
            .map_err(|e| match e {
                GetDeckProfileError::Forbidden => ShareDeckError::Forbidden,
                GetDeckProfileError::NotFound => ShareDeckError::NotFound,
                other @ (GetDeckProfileError::Database(_)
                | GetDeckProfileError::DeckProfileFromDb(_)) => {
                    ShareDeckError::Database(other.into())
                }
            })?;
        self.deck_repo.set_share_token(request.deck_id).await
    }

    async fn unshare_deck(&self, request: &GetDeckProfile) -> Result<(), ShareDeckError> {
        self.fetch_deck_profile(request)
            .await
            .map_err(|e| match e {
                GetDeckProfileError::Forbidden => ShareDeckError::Forbidden,
                GetDeckProfileError::NotFound => ShareDeckError::NotFound,
                other @ (GetDeckProfileError::Database(_)
                | GetDeckProfileError::DeckProfileFromDb(_)) => {
                    ShareDeckError::Database(other.into())
                }
            })?;
        self.deck_repo.clear_share_token(request.deck_id).await
    }

    async fn fetch_shared_deck(&self, token: Uuid) -> Result<SharedDeck, GetSharedDeckError> {
        // The token is the capability: resolving it yields the owner's id,
        // which satisfies the ownership checks along the normal fetch_deck path.
        let (deck_id, owner_id) = self
            .deck_repo
            .fetch_deck_id_by_share_token(token)
            .await
            .map_err(GetSharedDeckError::Database)?
            .ok_or(GetSharedDeckError::NotFound)?;

        let request = GetDeckProfile::new(owner_id, deck_id);
        let deck = self.fetch_deck(&request).await?;

        let cz_ids: ScryfallDataIds = [
            deck.deck_profile.commander_id,
            deck.deck_profile.partner_commander_id,
            deck.deck_profile.background_id,
            deck.deck_profile.signature_spell_id,
        ]
        .into_iter()
        .flatten()
        .collect();
        let cz_cards: HashMap<Uuid, Card> = if cz_ids.is_empty() {
            HashMap::new()
        } else {
            self.card_repo
                .fetch_cards(&cz_ids)
                .await
                .map_err(|e| GetSharedDeckError::Database(e.into()))?
                .into_iter()
                .map(|c| (c.scryfall_data.id, c))
                .collect()
        };

        let commander = deck
            .deck_profile
            .commander_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let partner_commander = deck
            .deck_profile
            .partner_commander_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let background = deck
            .deck_profile
            .background_id
            .and_then(|id| cz_cards.get(&id).cloned());
        let signature_spell = deck
            .deck_profile
            .signature_spell_id
            .and_then(|id| cz_cards.get(&id).cloned());

        // Tokens the deck's cards produce, same derivation as `fetch_deck_tokens`,
        // so the public shared page matches the app without an authed call.
        let token_ids: ScryfallDataIds = deck
            .entries
            .iter()
            .filter_map(|e| e.card.scryfall_data.all_parts.as_ref())
            .flat_map(|parts| parts.iter())
            .filter(|rc| rc.component == "token")
            .map(|rc| rc.id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let tokens: Vec<Card> = if token_ids.is_empty() {
            Vec::new()
        } else {
            self.card_repo
                .fetch_cards(&token_ids)
                .await
                .map_err(|e| GetSharedDeckError::Database(e.into()))?
        };

        Ok(SharedDeck {
            deck,
            commander,
            partner_commander,
            background,
            signature_spell,
            tokens,
        })
    }
}

/// The unresolved entries for cards an import holds more copies of than a card may, by name.
fn too_large(mut names: Vec<String>) -> impl Iterator<Item = UnresolvedCard> {
    names.sort();
    names.into_iter().map(|name| UnresolvedCard {
        name,
        reason: "quantity too large".to_string(),
    })
}

/// The decks as the scoring statements read them: a JSON array of
/// `{"colors": [WUBRG letters], "profile": {otag: weight} | null}`, one per deck, beside its
/// profile in `profiles`.
fn deck_profiles_json(
    decks: &[ProfiledDeck],
    profiles: &[Option<DeckTagProfile>],
) -> serde_json::Value {
    serde_json::Value::Array(
        decks
            .iter()
            .zip(profiles)
            .map(|(deck, profile)| {
                serde_json::json!({
                    "colors": deck.colors,
                    "profile": profile.as_ref().map(|profile| profile.weights.clone()),
                })
            })
            .collect(),
    )
}

/// Decks per color: each deck counts once per color it has.
fn color_decks(decks: &[ProfiledDeck]) -> HashMap<String, u32> {
    let mut color_decks: HashMap<String, u32> = HashMap::new();
    for deck in decks {
        let colors: HashSet<&String> = deck.colors.iter().collect();
        for color in colors {
            let count = color_decks.entry(color.clone()).or_default();
            // A display tally; it caps like the deck count.
            *count = count.saturating_add(1);
        }
    }
    color_decks
}
