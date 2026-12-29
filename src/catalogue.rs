use crate::{
    cards::{CardId, CardType, Rarity, Thresholds, card_by_name},
    deck::{DeckEntry, DeckZone},
    generated_cards::CARDS,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

/// A physical edition. Multiple editions can count against the same deck limit.
#[derive(Debug, Serialize)]
pub struct Printing {
    pub printing_id: &'static str,
    pub codex_id: &'static str,
    pub slug: &'static str,
    pub set_code: &'static str,
    pub set_name: &'static str,
    pub finish: &'static str,
    pub released: &'static str,
    /// Registry comparison against its current face. None means unknown.
    pub printed_as_current: Option<bool>,
    pub has_back: bool,
    pub product: &'static str,
}

/// One engine definition. Local tokens and variants can lack external identifiers.
#[derive(Debug, Serialize)]
pub struct Card {
    #[serde(skip)]
    pub id: CardId,
    pub codex_id: Option<&'static str>,
    pub publisher_slug: Option<&'static str>,
    pub name: &'static str,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub is_token: bool,
    pub rarity: Rarity,
    pub cost: Option<u8>,
    pub attack: Option<i8>,
    pub defence: Option<i8>,
    pub life: Option<i8>,
    /// Source elements for display. Gameplay can infer additional token elements.
    pub elements: Vec<String>,
    pub thresholds: Thresholds,
    pub sets: &'static [&'static str],
    pub subtypes: Vec<String>,
    /// Printed keyword parameters, including numeric movement and ranged values.
    pub keywords: BTreeMap<String, serde_json::Value>,
    pub rules_text: String,
    pub back_text: Option<String>,
    /// Whether the registry flags errata. None means no registry record.
    pub errata: Option<bool>,
    pub printings: Vec<Printing>,
    /// Official decisions with explicit examples for this card.
    pub ruling_ids: Vec<&'static str>,
}

/// A reviewed decision with provenance and tested examples.
#[derive(Debug, Serialize, Deserialize)]
pub struct Ruling {
    pub source: String,
    pub section: String,
    pub reviewed: String,
    pub decision: String,
    pub examples: Vec<RulingExample>,
}

/// A card, hook and ordinal identify the clause in the analysis report.
#[derive(Debug, Serialize, Deserialize)]
pub struct RulingExample {
    pub card: String,
    pub hook: String,
    pub ordinal: usize,
    pub scenario: String,
}

/// Serialize this snapshot directly to export the card list and ruling index.
#[derive(Serialize)]
pub struct Catalogue {
    cards: Vec<Card>,
    rulings: BTreeMap<&'static str, Ruling>,
    #[serde(skip)]
    definitions: HashMap<&'static str, CardId>,
    #[serde(skip)]
    editions: HashMap<&'static str, (CardId, usize)>,
}

/// Browse cards, editions and reviewed rulings. The embedded index loads once
/// on first use without network or filesystem access. Serialize it to export
/// stable public identifiers without build-local numeric IDs.
/// Rules text comes from the engine source and can differ from a printing.
pub fn catalogue() -> &'static Catalogue {
    static INDEX: LazyLock<Catalogue> = LazyLock::new(Catalogue::load);
    &INDEX
}

impl Catalogue {
    /// All definitions, including local-only tokens and variants.
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// Copy serials and registration marks do not change card metadata.
    pub fn card(&self, id: CardId) -> Option<&Card> {
        self.cards.get(usize::from(id.0))
    }

    /// Resolve an exact Codex ID, printing ID, publisher or printing slug,
    /// or a case-insensitive card name. Marks on registered names are preserved.
    pub fn resolve(&self, key: &str) -> Option<CardId> {
        let key = key.trim();
        self.definitions
            .get(key)
            .copied()
            .or_else(|| self.editions.get(key).map(|&(id, _)| id))
            .or_else(|| card_by_name(key))
    }

    /// Look up one edition without collapsing it to its game identity.
    pub fn printing(&self, key: &str) -> Option<&Printing> {
        let &(id, slot) = self.editions.get(key.trim())?;
        self.card(id)?.printings.get(slot)
    }

    /// Resolve an import row without expanding the quantity. Pass all resolved
    /// rows to [crate::deck::validate_entries] together, including the avatar.
    pub fn deck_entry(&self, key: &str, zone: DeckZone, quantity: usize) -> Option<DeckEntry> {
        Some(DeckEntry {
            card: self.resolve(key)?,
            zone,
            quantity,
        })
    }

    /// Browse rules by stable decision key.
    pub fn rulings(&self) -> &BTreeMap<&'static str, Ruling> {
        &self.rulings
    }

    /// Search both faces, names and subtypes, or match an exact external key.
    /// Chain iterator filters for type, thresholds, rarity or printing attributes.
    pub fn search(&self, query: &str) -> impl Iterator<Item = &Card> {
        let id = self.resolve(query);
        let needle = query.trim().to_lowercase();
        self.cards.iter().filter(move |card| {
            let matches = |s: &str| s.to_lowercase().contains(&needle);
            needle.is_empty()
                || id.is_some_and(|id| id.0 == card.id.0)
                || matches(card.name)
                || matches(&card.rules_text)
                || card.back_text.as_deref().is_some_and(matches)
                || card.subtypes.iter().any(|s| matches(s))
        })
    }

    fn load() -> Self {
        #[derive(Deserialize)]
        struct Face {
            name: String,
            text: String,
            #[serde(rename = "flipText")]
            back: Option<String>,
            elements: Vec<String>,
            subtypes: Vec<String>,
            keywords: BTreeMap<String, serde_json::Value>,
        }

        let faces: Vec<Face> =
            serde_json::from_str(include_str!("../cards/catalogue.json")).expect("catalogue faces");
        let mut cards = Vec::with_capacity(CARDS.len());
        let mut definitions = HashMap::new();
        let mut editions = HashMap::new();
        let registry = include_str!("../spec/audit/kairos-cards.tsv")
            .lines()
            .skip(1);
        assert_eq!(faces.len(), CARDS.len());
        assert_eq!(registry.clone().count(), CARDS.len());
        for ((def, face), row) in CARDS.iter().zip(faces).zip(registry) {
            let fields: Vec<_> = row.split('\t').collect();
            let [index, name, _, codex, slug, _, errata, ..] = fields[..] else {
                panic!("invalid card row")
            };
            assert_eq!(index.parse::<u16>(), Ok(def.id));
            assert_eq!(def.name, name);
            assert_eq!(face.name, name);
            let id = CardId(def.id);
            let codex_id = (codex != "-").then_some(codex);
            let publisher_slug = (slug != "-").then_some(slug);
            for key in codex_id.into_iter().chain(publisher_slug) {
                assert!(
                    definitions.insert(key, id).is_none(),
                    "duplicate card key {key}"
                );
            }
            cards.push(Card {
                id,
                codex_id,
                publisher_slug,
                name,
                card_type: def.card_type,
                is_token: def.is_token,
                rarity: def.rarity,
                cost: def.cost,
                attack: def.attack,
                defence: def.defence,
                life: def.life,
                elements: face.elements,
                thresholds: def.thresholds,
                sets: def.sets,
                subtypes: face.subtypes,
                keywords: face.keywords,
                rules_text: face.text,
                back_text: face.back,
                errata: (errata != "-").then(|| errata.parse().expect("invalid errata flag")),
                printings: Vec::new(),
                ruling_ids: Vec::new(),
            });
        }

        for row in include_str!("../spec/audit/kairos-printings.tsv")
            .lines()
            .skip(1)
        {
            let fields: Vec<_> = row.split('\t').collect();
            let [
                printing_id,
                name,
                codex_id,
                slug,
                set_name,
                finish,
                released,
                current,
                back,
                _,
                product,
                ..,
            ] = fields[..]
            else {
                panic!("invalid printing row")
            };
            let id = definitions[codex_id];
            let card = &mut cards[usize::from(id.0)];
            assert_eq!(card.name, name);
            for key in [printing_id, slug] {
                assert!(
                    !definitions.contains_key(key)
                        && editions.insert(key, (id, card.printings.len())).is_none(),
                    "duplicate printing key {key}"
                );
            }
            card.printings.push(Printing {
                printing_id,
                codex_id,
                slug,
                set_code: slug.split_once('-').expect("set prefix").0,
                set_name,
                finish,
                released,
                printed_as_current: (current != "null")
                    .then(|| current.parse().expect("invalid printing flag")),
                has_back: back.parse().expect("invalid back flag"),
                product,
            });
        }

        let rulings: BTreeMap<&str, Ruling> =
            serde_json::from_str(include_str!("../spec/rulings.json")).expect("reviewed rulings");
        for (&key, ruling) in &rulings {
            for example in &ruling.examples {
                let id = card_by_name(&example.card).expect("ruling references unknown card");
                let keys = &mut cards[usize::from(id.0)].ruling_ids;
                if keys.last() != Some(&key) {
                    keys.push(key);
                }
            }
        }
        Self {
            cards,
            rulings,
            definitions,
            editions,
        }
    }
}
