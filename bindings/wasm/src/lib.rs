//! WebAssembly bindings for `sorcery-engine` with compile-time TypeScript types.
//!
//! `tsify` generates `.d.ts` definitions directly from these Rust structs so
//! TypeScript callers get compile-time safety with no hand-maintained schemas.

use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

#[cfg(feature = "deck")]
use sorcery_engine::session::{
    CardId, DeckEntry, DeckSpec, DeckZone, GameFormat, card_by_name, validate_entries,
};
#[cfg(feature = "session")]
use sorcery_engine::session::{
    Choice, ChoiceSource, Decision, DeckChoice, EntityRef, GameConfig, Player, Session, Viewer,
};

#[cfg(feature = "deck")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
pub enum JsGameFormat {
    Constructed,
    Casual,
    Limited,
}

#[cfg(feature = "deck")]
impl From<JsGameFormat> for GameFormat {
    fn from(f: JsGameFormat) -> Self {
        match f {
            JsGameFormat::Constructed => GameFormat::Constructed,
            JsGameFormat::Casual => GameFormat::Casual,
            JsGameFormat::Limited => GameFormat::Limited,
        }
    }
}

#[cfg(feature = "deck")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
pub enum JsDeckZone {
    Avatar,
    Spellbook,
    Atlas,
    Collection,
}

#[cfg(feature = "deck")]
impl From<JsDeckZone> for DeckZone {
    fn from(z: JsDeckZone) -> Self {
        match z {
            JsDeckZone::Avatar => DeckZone::Avatar,
            JsDeckZone::Spellbook => DeckZone::Spellbook,
            JsDeckZone::Atlas => DeckZone::Atlas,
            JsDeckZone::Collection => DeckZone::Collection,
        }
    }
}

#[cfg(feature = "deck")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
pub struct JsDeckRow {
    pub zone: JsDeckZone,
    pub name: String,
    pub quantity: usize,
}

#[cfg(feature = "deck")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
pub struct JsDeckSpec {
    pub avatar: u16,
    pub spellbook: Vec<u16>,
    pub atlas: Vec<u16>,
    pub collection: Vec<u16>,
}

#[cfg(feature = "deck")]
fn card_id(raw: u16) -> CardId {
    CardId(raw)
}

#[cfg(feature = "deck")]
impl From<JsDeckSpec> for DeckSpec {
    fn from(d: JsDeckSpec) -> Self {
        DeckSpec {
            avatar: card_id(d.avatar),
            spellbook: d.spellbook.into_iter().map(card_id).collect(),
            atlas: d.atlas.into_iter().map(card_id).collect(),
            collection: d.collection.into_iter().map(card_id).collect(),
        }
    }
}

#[cfg(feature = "session")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
pub struct JsGameConfig {
    pub decks: [JsDeckSpec; 2],
    #[serde(default)]
    pub references: [Option<u16>; 2],
    pub seed: u32,
    pub first_player: u8,
    pub format: JsGameFormat,
}

/// A pile as decisions serialize it, or its bare name.
#[cfg(feature = "session")]
#[derive(Tsify, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JsDeckChoice {
    Choice(#[tsify(type = "{ variant: \"Spellbook\" } | { variant: \"Atlas\" }")] DeckChoice),
    Name(String),
}

#[cfg(feature = "session")]
#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JsChoiceSource {
    Realm {
        #[tsify(type = "{ unit: number } | { artifact: number } | { aura: number } | { site: number }")]
        entity: EntityRef,
    },
    Hand { index: usize },
    Cemetery { owner: u8, index: usize },
    Collection {
        #[tsify(type = "number | [number, number, number]")]
        card: CardId,
    },
    Deck { deck: JsDeckChoice },
    Stolen { index: usize },
    Prompt,
}

/// Resolve a card name (including pre-game marks) and return its build-local ID, or `undefined`.
#[cfg(feature = "deck")]
#[wasm_bindgen(js_name = cardByName)]
pub fn card_by_name_js(name: &str) -> Option<u16> {
    card_by_name(name).map(|id| id.0)
}

/// Validate typed `{ zone, name, quantity }` deck rows against `format`.
/// Returns an array of violation strings (empty when legal).
#[cfg(feature = "deck")]
#[wasm_bindgen(js_name = validateDeck)]
pub fn validate_deck(format: JsGameFormat, rows: Vec<JsDeckRow>) -> Vec<String> {
    let mut entries = Vec::with_capacity(rows.len());
    let mut unknown = Vec::new();
    for row in rows {
        match card_by_name(&row.name) {
            Some(card) => entries.push(DeckEntry {
                zone: row.zone.into(),
                card,
                quantity: row.quantity,
            }),
            None => unknown.push(format!("unknown card: {}", row.name)),
        }
    }
    if !unknown.is_empty() {
        return unknown;
    }
    match validate_entries(format.into(), &entries) {
        Ok(()) => Vec::new(),
        Err(violations) => violations.into_iter().map(|v| v.to_string()).collect(),
    }
}

/// Hosted match session exposed to JavaScript/TypeScript with typed inputs.
#[cfg(feature = "session")]
#[wasm_bindgen]
pub struct WasmSession {
    inner: Session,
    decisions: [Option<Decision>; 2],
}

#[cfg(feature = "session")]
#[wasm_bindgen]
impl WasmSession {
    /// Create a validated match session from a typed `JsGameConfig`.
    #[wasm_bindgen(constructor)]
    pub fn new(config: JsGameConfig) -> Result<WasmSession, JsValue> {
        let [d0, d1] = config.decks;
        let cfg = GameConfig {
            decks: [d0.into(), d1.into()],
            references: [
                config.references[0].map(card_id),
                config.references[1].map(card_id),
            ],
            seed: config.seed,
            first_player: config.first_player,
            format: config.format.into(),
        };
        let inner = Session::new(cfg).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self {
            inner,
            decisions: [None, None],
        })
    }

    /// Current accepted revision count.
    pub fn revision(&self) -> u64 {
        self.inner.revision()
    }

    /// Seat indices (`0` or `1`) that can currently act.
    #[wasm_bindgen(js_name = pendingPlayers)]
    pub fn pending_players(&self) -> Vec<u8> {
        self.inner.pending_players().map(u8::from).collect()
    }

    /// Return a full renderable `Observation` as JSON for `seat` (`0 | 1`),
    /// or a public-only spectator observation when `seat = 255`.
    #[wasm_bindgen(js_name = observeJson)]
    pub fn observe_json(&self, seat: u8) -> Result<String, JsValue> {
        let obs = match seat {
            0 | 1 => self.inner.observe(Player::try_from(seat).unwrap()),
            _ => self.inner.observe_spectator(),
        };
        serde_json::to_string(&obs).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Issue and cache the current decision for `seat` (`0` or `1`), returning JSON or `undefined`.
    #[wasm_bindgen(js_name = decisionJson)]
    pub fn decision_json(&mut self, seat: u8) -> Result<Option<String>, JsValue> {
        let player = Player::try_from(seat).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let decision = self.inner.decision(player);
        let json = decision
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.decisions[usize::from(seat)] = decision;
        Ok(json)
    }

    /// Return JSON array of legal `Choice`s from a typed `JsChoiceSource`.
    #[wasm_bindgen(js_name = choicesFrom)]
    pub fn choices_from(&self, seat: u8, source: JsChoiceSource) -> Result<String, JsValue> {
        let decision = self
            .decisions
            .get(usize::from(seat))
            .and_then(|d| d.as_ref())
            .ok_or_else(|| JsValue::from_str("no cached decision for seat; call decisionJson first"))?;
        let src = match source {
            JsChoiceSource::Realm { entity } => ChoiceSource::Realm { entity },
            JsChoiceSource::Hand { index } => ChoiceSource::Hand { index },
            JsChoiceSource::Cemetery { owner, index } => ChoiceSource::Cemetery {
                owner: Player::try_from(owner).map_err(|e| JsValue::from_str(&e.to_string()))?,
                index,
            },
            JsChoiceSource::Collection { card } => ChoiceSource::Collection { card },
            JsChoiceSource::Deck { deck } => ChoiceSource::Deck {
                deck: match deck {
                    JsDeckChoice::Choice(deck) => deck,
                    JsDeckChoice::Name(name) => match name.as_str() {
                        "Spellbook" | "spellbook" => DeckChoice::Spellbook,
                        "Atlas" | "atlas" => DeckChoice::Atlas,
                        other => return Err(JsValue::from_str(&format!("unknown deck: {other}"))),
                    },
                },
            },
            JsChoiceSource::Stolen { index } => ChoiceSource::Stolen { index },
            JsChoiceSource::Prompt => ChoiceSource::Prompt,
        };
        let choices = decision.choices_from(src);
        serde_json::to_string(&choices).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Independent position for analysis. Issue fresh decisions on this session.
    #[wasm_bindgen(js_name = forkForStudy)]
    pub fn fork_for_study(&self) -> WasmSession {
        WasmSession { inner: self.inner.fork_for_study(), decisions: [None, None] }
    }

    /// Trusted host only. Returns the accepted action and public effects as JSON.
    #[wasm_bindgen(js_name = submitWithReceiptJson)]
    pub fn submit_with_receipt_json(&mut self, seat: u8, choice_json: &str) -> Result<String, JsValue> {
        let (player, choice) = self.parse_choice(seat, choice_json)?;
        let receipt = self.inner
            .submit_with_receipt(player, self.decisions[usize::from(seat)].as_ref().unwrap(), choice)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.decisions = [None, None];
        serde_json::to_string(&receipt).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Submit a JSON `Choice` against the cached decision for `seat`.
    #[wasm_bindgen(js_name = submitJson)]
    pub fn submit_json(&mut self, seat: u8, choice_json: &str) -> Result<(), JsValue> {
        let (player, choice) = self.parse_choice(seat, choice_json)?;
        let decision = self.decisions[usize::from(seat)].as_ref().unwrap();
        self.inner
            .submit(player, decision, choice)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.decisions = [None, None];
        Ok(())
    }

    fn parse_choice(&self, seat: u8, choice_json: &str) -> Result<(Player, Choice), JsValue> {
        let player = Player::try_from(seat).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let choice: Choice = serde_json::from_str(choice_json)
            .map_err(|e| JsValue::from_str(&format!("invalid Choice JSON: {e}")))?;
        self
            .decisions
            .get(usize::from(seat))
            .and_then(|d| d.as_ref())
            .ok_or_else(|| JsValue::from_str("no cached decision for seat; call decisionJson first"))?;
        Ok((player, choice))
    }

    /// Return viewer-redacted events after `since_revision` as JSON.
    #[wasm_bindgen(js_name = eventsSinceJson)]
    pub fn events_since_json(&self, seat: u8, since_revision: u64) -> Result<String, JsValue> {
        let viewer = match seat {
            0 | 1 => Viewer::Seat(Player::try_from(seat).unwrap()),
            _ => Viewer::spectator(),
        };
        let events = self.inner.events_since(viewer, since_revision);
        serde_json::to_string(&events).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

#[cfg(all(test, feature = "session"))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn choice_sources_accept_every_documented_form() {
        for deck in [json!({ "variant": "Atlas" }), json!("Atlas"), json!("atlas")] {
            let source = json!({ "type": "deck", "deck": deck });
            assert!(serde_json::from_value::<JsChoiceSource>(source).is_ok());
        }
        for card in [json!(3), json!([3, 1, 0])] {
            let source = json!({ "type": "collection", "card": card });
            assert!(serde_json::from_value::<JsChoiceSource>(source).is_ok());
        }
    }
}
