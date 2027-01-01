//! WebAssembly bindings for `sorcery-engine`.
//!
//! Values cross as plain objects in the engine's serialized form, and
//! `types.d.ts` is generated from the same Rust types. Every refusal is an
//! `Error` with a stable `code`.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use sorcery_engine::session::{
    CardId, DeckEntry, DeckSpec, DeckZone, GameFormat, card_by_name, validate_entries,
};
#[cfg(feature = "session")]
use sorcery_engine::{
    session::{
        Choice, ChoiceSource, Decision, Event, GameConfig, MovePath, Observation, Player, Receipt,
        Replay, ReplayError, Session, SetupError, SpecialChoice, SubmitError, Viewer,
    },
    ecs::observation::StolenCastChoice,
    engine::Action,
    state::TournamentRules,
};

#[cfg(feature = "session")]
#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = include_str!("../types.d.ts");

#[cfg(feature = "session")]
#[wasm_bindgen(typescript_custom_section)]
const SESSION_TYPES: &str = r#"
/** One seat's view, or only what both players can see. */
export type Viewer = Player | "spectator";

/** One more legal step of a route. Pass `path` back to extend or choose it. */
export type RouteExtension = { path: MovePath; destination: Loc };

/** One choice, where it starts, and what it does: exactly one of the last three is present. */
export type DecisionOption = {
  choice: Choice;
  source: ChoiceSource;
  action?: Action;
  stolen?: StolenCastChoice;
  special?: SpecialChoice;
};

/** A choice and the revision of the decision that offered it. */
export type Reply = { revision: number; choice: Choice };
"#;

#[cfg(not(feature = "session"))]
#[wasm_bindgen(typescript_custom_section)]
const CARD_TYPE: &str = r#"
/** A catalogue ID. A copy with a game serial or a pre-game mark is `[id, serial, mark]`. */
export type Card = number | [id: number, serial: number, mark: number];
"#;

#[wasm_bindgen(typescript_custom_section)]
const ERROR_TYPES: &str = r#"
export type ErrorCode =
  /** An argument has the wrong shape. */
  | "invalid_input"
  /** A deck breaks its format's rules. `violations` says how, and `Match` adds `seat`. */
  | "illegal_deck"
  /** A deck or its public reference is malformed. `seat` says whose. */
  | "invalid_deck"
  /** This seat has nothing to decide now. */
  | "no_decision"
  /** The reply answers an earlier revision. Ask for the decision again. */
  | "stale"
  /** The decision does not offer this choice. */
  | "invalid_choice"
  /** The engine refused the choice. Keep the message on the host. */
  | "rejected"
  /** The recovery log is damaged or belongs to another build. */
  | "invalid_replay";

/** What every function in this package throws. */
export interface EngineError extends Error {
  name: "EngineError";
  code: ErrorCode;
  seat?: 0 | 1;
  violations?: string[];
}
"#;

/// A refusal that JavaScript can branch on. See `EngineError` in TypeScript.
#[derive(Debug, Default)]
pub struct EngineError {
    code: &'static str,
    message: String,
    seat: Option<u8>,
    violations: Vec<String>,
}

impl EngineError {
    fn new(code: &'static str, message: impl ToString) -> Self {
        Self { code, message: message.to_string(), ..Self::default() }
    }

    fn input(message: impl ToString) -> Self {
        Self::new("invalid_input", message)
    }
}

impl From<EngineError> for JsValue {
    fn from(error: EngineError) -> Self {
        let value = js_sys::Error::new(&error.message);
        value.set_name("EngineError");
        let set = |key: &str, field: JsValue| {
            js_sys::Reflect::set(&value, &key.into(), &field).expect("a new Error accepts properties");
        };
        set("code", error.code.into());
        if let Some(seat) = error.seat {
            set("seat", seat.into());
        }
        if !error.violations.is_empty() {
            set("violations", error.violations.into());
        }
        value.into()
    }
}

#[cfg(feature = "session")]
impl From<SetupError> for EngineError {
    fn from(error: SetupError) -> Self {
        let message = error.to_string();
        match error {
            SetupError::IllegalDeck { seat, violations } => Self {
                seat: Some(seat.into()),
                violations: violations.iter().map(ToString::to_string).collect(),
                ..Self::new("illegal_deck", message)
            },
            SetupError::InvalidDeck { seat, .. } => {
                Self { seat: Some(seat.into()), ..Self::new("invalid_deck", message) }
            }
            _ => Self::new("invalid_deck", message),
        }
    }
}

#[cfg(feature = "session")]
impl From<SubmitError> for EngineError {
    fn from(error: SubmitError) -> Self {
        let code = match error {
            SubmitError::Stale => "stale",
            SubmitError::InvalidChoice => "invalid_choice",
            _ => "rejected",
        };
        Self::new(code, error)
    }
}

#[cfg(feature = "session")]
impl From<ReplayError> for EngineError {
    fn from(error: ReplayError) -> Self {
        match error {
            ReplayError::Setup(setup) => setup.into(),
            other => Self::new("invalid_replay", other),
        }
    }
}

/// Reads a plain JavaScript value the way the engine reads its own JSON.
fn read<T: DeserializeOwned>(what: &str, value: &JsValue) -> Result<T, EngineError> {
    let invalid = |why: String| EngineError::input(format!("invalid {what}: {why}"));
    let text = js_sys::JSON::stringify(value).map_err(|_| invalid("not plain data".into()))?;
    let text = text.as_string().ok_or_else(|| invalid("missing".into()))?;
    serde_json::from_str(&text).map_err(|error| invalid(error.to_string()))
}

fn write(value: &impl Serialize) -> JsValue {
    let text = serde_json::to_string(value).expect("engine values serialize");
    js_sys::JSON::parse(&text).expect("serde_json writes valid JSON")
}

fn write_some(value: Option<&impl Serialize>) -> JsValue {
    value.map_or(JsValue::UNDEFINED, write)
}

#[derive(Tsify, Serialize, Deserialize)]
pub enum Format {
    Constructed,
    Casual,
    Limited,
}

impl From<Format> for GameFormat {
    fn from(format: Format) -> Self {
        match format {
            Format::Constructed => GameFormat::Constructed,
            Format::Casual => GameFormat::Casual,
            Format::Limited => GameFormat::Limited,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Zone {
    Avatar,
    Spellbook,
    Atlas,
    Collection,
}

impl From<Zone> for DeckZone {
    fn from(zone: Zone) -> Self {
        match zone {
            Zone::Avatar => DeckZone::Avatar,
            Zone::Spellbook => DeckZone::Spellbook,
            Zone::Atlas => DeckZone::Atlas,
            Zone::Collection => DeckZone::Collection,
        }
    }
}

#[derive(Tsify, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckRow {
    #[tsify(type = "\"Avatar\" | \"Spellbook\" | \"Atlas\" | \"Collection\"")]
    pub zone: Zone,
    pub name: String,
    pub quantity: usize,
}

/// A deck as card IDs, from `buildDeck` or `resolveCard`. The engine shuffles
/// the piles. It refuses a mark the card does not take, and any serial.
#[derive(Tsify, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    #[tsify(type = "Card")]
    pub avatar: CardId,
    #[tsify(type = "Card[]")]
    pub spellbook: Vec<CardId>,
    #[tsify(type = "Card[]")]
    pub atlas: Vec<CardId>,
    #[tsify(type = "Card[]")]
    pub collection: Vec<CardId>,
}

impl From<Deck> for DeckSpec {
    fn from(deck: Deck) -> Self {
        DeckSpec {
            avatar: deck.avatar,
            spellbook: deck.spellbook,
            atlas: deck.atlas,
            collection: deck.collection,
        }
    }
}

/// Everything that fixes a deal. Keep it on the host.
#[cfg(feature = "session")]
#[derive(Tsify, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchConfig {
    pub decks: [Deck; 2],
    /// Public cards beside the decks. Dragonlord needs its Dragon here.
    #[serde(default)]
    #[tsify(optional, type = "[Card | null, Card | null]")]
    pub references: [Option<CardId>; 2],
    pub seed: u32,
    #[tsify(type = "Player")]
    pub first_player: Player,
    pub format: Format,
    /// Optional event rules. Leave them out for the standard rules.
    #[serde(default)]
    #[tsify(optional, type = "{ second_player_look?: boolean; ignore_simultaneous_death_blows?: boolean }")]
    pub tournament: TournamentRules,
}

#[cfg(feature = "session")]
impl From<MatchConfig> for GameConfig {
    fn from(config: MatchConfig) -> Self {
        GameConfig {
            decks: config.decks.map(Into::into),
            references: config.references,
            seed: config.seed,
            first_player: config.first_player,
            format: config.format.into(),
            tournament: config.tournament,
        }
    }
}

#[cfg(feature = "session")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    revision: u64,
    choice: Choice,
}

#[cfg(feature = "session")]
#[derive(Serialize)]
struct DecisionOption<'a> {
    choice: Choice,
    source: ChoiceSource,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<&'a Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stolen: Option<&'a StolenCastChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    special: Option<&'a SpecialChoice>,
}

#[cfg(feature = "session")]
fn options(decision: &Decision) -> Vec<DecisionOption<'_>> {
    let view = decision.observation();
    let describe = |(choice, source)| {
        let mut option = DecisionOption { choice, source, action: None, stolen: None, special: None };
        match choice {
            Choice::Visible(i) => option.action = Some(&view.visible_choices[i]),
            Choice::Stolen(i) => option.stolen = Some(&view.stolen_choices[i]),
            Choice::Special(i) => option.special = Some(&decision.special_choices()[i]),
            Choice::Route { .. } | Choice::Cargo { .. } => unreachable!("built a step at a time"),
        }
        option
    };
    decision.options().map(describe).collect()
}

#[cfg(feature = "session")]
#[derive(Serialize)]
struct RouteExtension {
    path: MovePath,
    destination: Option<sorcery_engine::grid::Loc>,
}

/// Resolve a card name and return its build-local ID, or `undefined`.
/// The ID drops a pre-game mark. Build decks with `resolveCard`.
#[wasm_bindgen(js_name = cardByName)]
pub fn card_by_name_js(name: &str) -> Option<u16> {
    card_by_name(name).map(|id| id.0)
}

/// Resolve a card name for a deck pile, or return `undefined`. Keeps a pre-game
/// mark such as `Treasure Map [X=B2]`.
#[wasm_bindgen(js_name = resolveCard, unchecked_return_type = "Card | undefined")]
pub fn resolve_card(name: &str) -> JsValue {
    write_some(card_by_name(name).as_ref())
}

/// Check a deck list against `format`. Returns what is wrong with it, so an
/// empty array means that the deck is legal.
#[wasm_bindgen(js_name = validateDeck)]
pub fn validate_deck(
    #[wasm_bindgen(unchecked_param_type = "Format")] format: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "DeckRow[]")] rows: &JsValue,
) -> Result<Vec<String>, EngineError> {
    Ok(violations(read("format", format)?, &read::<Vec<_>>("deck", rows)?))
}

/// Turn a deck list into the deck that `Match` takes. Throws `illegal_deck`
/// with the same violations that `validateDeck` returns. The order of the rows
/// affects the deal, so keep it to reproduce a match from its seed.
#[wasm_bindgen(js_name = buildDeck, unchecked_return_type = "Deck")]
pub fn build_deck(
    #[wasm_bindgen(unchecked_param_type = "Format")] format: &JsValue,
    #[wasm_bindgen(unchecked_param_type = "DeckRow[]")] rows: &JsValue,
) -> Result<JsValue, EngineError> {
    Ok(write(&build(read("format", format)?, read("deck", rows)?)?))
}

fn build(format: Format, rows: Vec<DeckRow>) -> Result<Deck, EngineError> {
    /// Far above any deck. Stops a huge quantity from exhausting memory.
    const MOST_CARDS: usize = 10_000;

    let total = rows.iter().fold(0, |total: usize, row| total.saturating_add(row.quantity));
    if total > MOST_CARDS {
        return Err(EngineError::input(format!("invalid deck: more than {MOST_CARDS} cards")));
    }
    let violations = violations(format, &rows);
    if !violations.is_empty() {
        let message = format!("illegal deck ({})", violations.join(") ("));
        return Err(EngineError { violations, ..EngineError::new("illegal_deck", message) });
    }
    let pile = |zone: Zone| -> Vec<CardId> {
        rows.iter()
            .filter(|row| row.zone == zone)
            .flat_map(|row| std::iter::repeat_n(card_by_name(&row.name).expect("a legal card"), row.quantity))
            .collect()
    };
    Ok(Deck {
        avatar: pile(Zone::Avatar)[0],
        spellbook: pile(Zone::Spellbook),
        atlas: pile(Zone::Atlas),
        collection: pile(Zone::Collection),
    })
}

fn violations(format: Format, rows: &[DeckRow]) -> Vec<String> {
    let mut entries = Vec::with_capacity(rows.len());
    let mut unknown = Vec::new();
    for row in rows {
        match card_by_name(&row.name) {
            Some(card) => entries.push(DeckEntry { zone: row.zone.into(), card, quantity: row.quantity }),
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

#[cfg(feature = "session")]
fn read_viewer(value: &JsValue) -> Result<Viewer, EngineError> {
    if value.as_string().as_deref() == Some("spectator") {
        return Ok(Viewer::spectator());
    }
    read::<Player>("viewer", value).map(Viewer::Seat)
}

#[cfg(feature = "session")]
fn read_path(path: Option<String>) -> Result<MovePath, EngineError> {
    path.map_or(Ok(MovePath::default()), |text| {
        serde_json::from_value(text.into()).map_err(|e| EngineError::input(format!("invalid path: {e}")))
    })
}

/// One hosted match. Keep it on the trusted host, and send each player only
/// their own observations, decisions and events.
#[cfg(feature = "session")]
#[wasm_bindgen]
pub struct Match {
    session: Session,
    /// The current decision for each seat, built on first use.
    issued: [Option<Decision>; 2],
}

#[cfg(feature = "session")]
impl Match {
    fn host(session: Session) -> Self {
        Self { session, issued: [None, None] }
    }

    fn issue(&mut self, seat: Player) -> Option<&Decision> {
        let slot = &mut self.issued[usize::from(seat)];
        if slot.is_none() {
            *slot = self.session.decision(seat);
        }
        slot.as_ref()
    }

    fn require(&mut self, seat: Player) -> Result<&Decision, EngineError> {
        self.issue(seat)
            .ok_or_else(|| EngineError::new("no_decision", format!("player {seat} has no decision to make")))
    }

    fn accept(&mut self, seat: Player, reply: Reply) -> Result<Receipt, EngineError> {
        if reply.revision != self.session.revision() {
            return Err(SubmitError::Stale.into());
        }
        self.require(seat)?;
        let decision = self.issued[usize::from(seat)].as_ref().expect("issued above");
        let receipt = self.session.submit_with_receipt(seat, decision, reply.choice)?;
        self.issued = [None, None];
        Ok(receipt)
    }

    fn resign(&mut self, seat: Player) -> Result<(), EngineError> {
        self.session.concede(seat)?;
        self.issued = [None, None];
        Ok(())
    }

    fn steps(&mut self, seat: Player, unit: u16, path: MovePath) -> Result<Vec<RouteExtension>, EngineError> {
        self.require(seat)?;
        let decision = self.issued[usize::from(seat)].as_ref().expect("issued above");
        let paths = self.session.route_extensions(seat, decision, unit, path)?;
        Ok(paths.into_iter().map(|path| RouteExtension { path, destination: path.destination() }).collect())
    }

    fn view(&self, viewer: Viewer) -> Observation {
        match viewer {
            Viewer::Seat(seat) => self.session.observe(seat),
            Viewer::Spectator { .. } => self.session.observe_spectator(),
        }
    }

    fn history(&self, viewer: Viewer, revision: u64) -> Vec<Event> {
        self.session.events_since(viewer, revision)
    }

    fn log(&self) -> Option<String> {
        self.session.replay().map(|log| serde_json::to_string(log).expect("a recovery log serializes"))
    }

    fn recover(log: &str, build: &str) -> Result<Self, EngineError> {
        let replay: Replay = serde_json::from_str(log).map_err(|e| EngineError::new("invalid_replay", e))?;
        Ok(Self::host(replay.restore(build)?))
    }
}

#[cfg(feature = "session")]
#[wasm_bindgen]
impl Match {
    /// Check both decks and deal. Throws `illegal_deck` with every violation.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "MatchConfig")] config: &JsValue,
    ) -> Result<Match, EngineError> {
        let config: MatchConfig = read("config", config)?;
        Ok(Self::host(Session::new(config.into())?))
    }

    /// Like the constructor, but keep a recovery log for `replayJson`.
    /// `build` names the engine revision that `restoreJson` must match.
    pub fn recording(
        #[wasm_bindgen(unchecked_param_type = "MatchConfig")] config: &JsValue,
        build: &str,
    ) -> Result<Match, EngineError> {
        let config: MatchConfig = read("config", config)?;
        Ok(Self::host(Session::recording(config.into(), build)?))
    }

    /// The recovery log, or `undefined` when the match is not recording.
    /// It holds both decks and the seed, so never send it to a player.
    #[wasm_bindgen(js_name = replayJson)]
    pub fn replay_json(&self) -> Option<String> {
        self.log()
    }

    /// Rebuild a match from `replayJson` output and continue recording.
    #[wasm_bindgen(js_name = restoreJson)]
    pub fn restore_json(log: &str, build: &str) -> Result<Match, EngineError> {
        Self::recover(log, build)
    }

    /// How many replies the match has accepted.
    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> f64 {
        self.session.revision() as f64
    }

    /// The seats that have a decision to make. Empty when the match is over.
    #[wasm_bindgen(js_name = pendingPlayers, unchecked_return_type = "Player[]")]
    pub fn pending_players(&self) -> JsValue {
        write(&self.session.pending_players().collect::<Vec<_>>())
    }

    /// What `viewer` can see now.
    #[wasm_bindgen(unchecked_return_type = "Observation")]
    pub fn observe(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Viewer")] viewer: &JsValue,
    ) -> Result<JsValue, EngineError> {
        Ok(write(&self.view(read_viewer(viewer)?)))
    }

    /// What `seat` must decide now, or `undefined`. Asking again is safe.
    #[wasm_bindgen(unchecked_return_type = "Decision | undefined")]
    pub fn decision(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
    ) -> Result<JsValue, EngineError> {
        Ok(write_some(self.issue(read("seat", seat)?)))
    }

    /// Every choice with its source and its action. Empty when `seat` has nothing to decide.
    /// Add longer routes and large loads with `routeExtensions` and `cargoChoice`.
    #[wasm_bindgen(unchecked_return_type = "DecisionOption[]")]
    pub fn options(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
    ) -> Result<JsValue, EngineError> {
        Ok(write(&self.issue(read("seat", seat)?).map(options).unwrap_or_default()))
    }

    /// The choices that start from one card, entity, pile or prompt.
    #[wasm_bindgen(js_name = choicesFrom, unchecked_return_type = "Choice[]")]
    pub fn choices_from(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "ChoiceSource")] source: &JsValue,
    ) -> Result<JsValue, EngineError> {
        let source: ChoiceSource = read("source", source)?;
        Ok(write(&self.require(read("seat", seat)?)?.choices_from(source)))
    }

    /// Every legal next step after `path`. Leave `path` out to start a route.
    #[wasm_bindgen(js_name = routeExtensions, unchecked_return_type = "RouteExtension[]")]
    pub fn route_extensions(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] unit: &JsValue,
        path: Option<String>,
    ) -> Result<JsValue, EngineError> {
        Ok(write(&self.steps(read("seat", seat)?, read("unit", unit)?, read_path(path)?)?))
    }

    /// The choice that moves `unit` along `path`, or `undefined` when it is not offered.
    #[wasm_bindgen(js_name = routeChoice, unchecked_return_type = "Choice | undefined")]
    pub fn route_choice(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] unit: &JsValue,
        path: Option<String>,
    ) -> Result<JsValue, EngineError> {
        let (unit, path) = (read("unit", unit)?, read_path(path)?);
        Ok(write_some(self.require(read("seat", seat)?)?.route_choice(unit, path).as_ref()))
    }

    /// The choice that loads or unloads these live IDs from the entry at `group`
    /// of the decision's `cargo`, or `undefined` when it is not offered.
    #[wasm_bindgen(js_name = cargoChoice, unchecked_return_type = "Choice | undefined")]
    pub fn cargo_choice(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] group: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number[]")] artifacts: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number[]")] passengers: &JsValue,
    ) -> Result<JsValue, EngineError> {
        let group = read("group", group)?;
        let artifacts: Vec<u16> = read("artifacts", artifacts)?;
        let passengers: Vec<u16> = read("passengers", passengers)?;
        let choice = self.require(read("seat", seat)?)?.cargo_choice(group, &artifacts, &passengers);
        Ok(write_some(choice.as_ref()))
    }

    /// Commit one reply. Throws `stale` unless it answers the current revision.
    /// The receipt is for the host: its choice and action can reveal a hand.
    #[wasm_bindgen(unchecked_return_type = "Receipt")]
    pub fn submit(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "Reply")] reply: &JsValue,
    ) -> Result<JsValue, EngineError> {
        Ok(write(&self.accept(read("seat", seat)?, read("reply", reply)?)?))
    }

    /// Concede for `seat`. The opponent wins.
    pub fn concede(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Player")] seat: &JsValue,
    ) -> Result<(), EngineError> {
        self.resign(read("seat", seat)?)
    }

    /// What `viewer` saw happen after `revision`. Pass 0 for the whole match.
    #[wasm_bindgen(js_name = eventsSince, unchecked_return_type = "Event[]")]
    pub fn events_since(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Viewer")] viewer: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] revision: &JsValue,
    ) -> Result<JsValue, EngineError> {
        Ok(write(&self.history(read_viewer(viewer)?, read("revision", revision)?)))
    }

    /// An independent copy at this revision, for previews. Its event history
    /// starts empty. Call `free` when you are done with it.
    #[wasm_bindgen(js_name = forkForStudy)]
    pub fn fork_for_study(&self) -> Match {
        Self::host(self.session.fork_for_study())
    }
}

// `JsValue` only exists on wasm32. These cover what the methods do before and
// after they convert. The examples' tests cover the JavaScript side.
#[cfg(all(test, feature = "session"))]
mod tests {
    use super::*;
    use serde_json::{from_value, json};
    use sorcery_engine::{
        session::EntityRef,
        effects::summon_token_at,
        engine::create_game_in_format,
        grid::Region,
        state::{Artifact, GameState, Phase, Site},
    };

    fn config() -> MatchConfig {
        let id = |name| card_by_name(name).unwrap();
        let deck = || Deck {
            avatar: id("Magician"),
            spellbook: vec![id("Grey Wolves"); 60],
            atlas: vec![],
            collection: vec![],
        };
        MatchConfig {
            decks: [deck(), deck()],
            references: [None; 2],
            seed: 17,
            first_player: Player::P0,
            format: Format::Constructed,
            tournament: TournamentRules::default(),
        }
    }

    /// One unit on square 6 of a board full of sites, in the first seat's main phase.
    fn board(unit: &str) -> (GameState, u16) {
        let deck = || DeckSpec {
            avatar: card_by_name("Sorcerer").unwrap(),
            spellbook: vec![],
            atlas: vec![],
            collection: vec![],
        };
        let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
        (state.phase, state.turn) = (Phase::Main, 3);
        for (sq, site) in state.sites.iter_mut().enumerate() {
            *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
        }
        let id = summon_token_at(&mut state, unit, 0, 6, Region::Surface).unwrap();
        state.units.iter_mut().find(|u| u.id == id).unwrap().entered_turn = 1;
        (state, id)
    }

    fn start(config: MatchConfig) -> Match {
        Match::host(Session::new(config.into()).unwrap())
    }

    fn visible(revision: u64, index: usize) -> Reply {
        from_value(json!({ "revision": revision, "choice": { "Visible": index } })).unwrap()
    }

    #[test]
    fn a_conceded_recording_restores_to_the_same_result() {
        assert_eq!(start(config()).log(), None);

        let mut live = Match::host(Session::recording(config().into(), "fixture").unwrap());
        live.accept(Player::P0, visible(0, 0)).unwrap();
        live.require(Player::P1).unwrap();
        live.resign(Player::P1).unwrap();
        assert!(live.issued.iter().all(Option::is_none));

        let log = live.log().unwrap();
        let restored = Match::recover(&log, "fixture").unwrap();
        assert_eq!(restored.session.revision(), 2);
        assert_eq!(restored.session.pending_players().count(), 0);
        for viewer in [Player::P0.into(), Player::P1.into(), Viewer::spectator()] {
            assert_eq!(restored.view(viewer), live.view(viewer));
            assert_eq!(restored.history(viewer, 0), live.history(viewer, 0));
        }
        assert_eq!(restored.log().unwrap(), log);
        assert_eq!(Match::recover(&log, "other").err().unwrap().code, "invalid_replay");
        assert_eq!(Match::recover("{", "fixture").err().unwrap().code, "invalid_replay");
    }

    #[test]
    fn a_reply_counts_only_at_the_revision_it_answers() {
        let mut game = start(config());
        let refused = |game: &mut Match, seat, reply| game.accept(seat, reply).unwrap_err().code;
        assert_eq!(refused(&mut game, Player::P0, visible(1, 0)), "stale");
        assert_eq!(refused(&mut game, Player::P0, visible(0, 65_535)), "invalid_choice");
        assert_eq!(game.accept(Player::P0, visible(0, 0)).unwrap().revision, 1);
        // The same reply arrives twice, and then the seat answers with nothing to decide.
        assert_eq!(refused(&mut game, Player::P0, visible(0, 0)), "stale");
        assert_eq!(refused(&mut game, Player::P0, visible(1, 0)), "no_decision");
        assert_eq!(game.session.revision(), 1);
    }

    #[test]
    fn an_illegal_deck_says_whose_it_is_and_why() {
        let mut short = config();
        short.decks[1].spellbook.truncate(10);
        let error = EngineError::from(Session::new(short.into()).err().unwrap());
        assert_eq!((error.code, error.seat), ("illegal_deck", Some(1)));
        assert_eq!(error.violations, ["Spellbook needs 50 more cards."]);
    }

    fn row(zone: Zone, name: &str, quantity: usize) -> DeckRow {
        DeckRow { zone, name: name.into(), quantity }
    }

    #[test]
    fn a_deck_list_becomes_a_deck_that_a_match_accepts() {
        let list = || vec![
            row(Zone::Spellbook, "Treasure Map [X=B2]", 1),
            row(Zone::Avatar, "Magician", 1),
            row(Zone::Spellbook, "Grey Wolves", 59),
        ];
        let deck = build(Format::Constructed, list()).unwrap();
        assert_eq!(deck.avatar, card_by_name("Magician").unwrap());
        assert_eq!(deck.spellbook.len(), 60);
        assert_eq!(deck.spellbook[0].registered().to_string(), "Treasure Map [X=B2]");
        assert!(deck.atlas.is_empty() && deck.collection.is_empty());
        let mut named = config();
        named.decks[0] = deck;
        start(named);
    }

    #[test]
    fn a_bad_deck_list_reports_what_validation_reports() {
        for rows in [
            vec![],
            vec![row(Zone::Avatar, "Magician", 2), row(Zone::Spellbook, "Grey Wolves", 60)],
            vec![row(Zone::Avatar, "Magician", 1), row(Zone::Spellbook, "Gray Wolves", 60)],
        ] {
            let expected = violations(Format::Constructed, &rows);
            let error = build(Format::Constructed, rows).err().unwrap();
            assert_eq!((error.code, &error.violations), ("illegal_deck", &expected));
            assert!(!expected.is_empty());
        }
        for quantity in [10_001, usize::MAX] {
            let rows = vec![row(Zone::Avatar, "Magician", 1), row(Zone::Spellbook, "Grey Wolves", quantity)];
            assert_eq!(build(Format::Casual, rows).err().unwrap().code, "invalid_input");
        }
    }

    #[test]
    fn every_option_carries_the_source_that_finds_it() {
        let (state, unit) = board("Cloud Spirit");
        let mut game = Match::host(Session::from_study_state(state));
        let decision = game.require(Player::P0).unwrap();
        let offered = options(decision);
        let view = decision.observation();
        assert_eq!(
            offered.len(),
            view.visible_choices.len() + view.stolen_choices.len() + decision.special_choices().len()
        );
        for option in &offered {
            assert!(decision.choices_from(option.source).contains(&option.choice));
            let details = [option.action.is_some(), option.stolen.is_some(), option.special.is_some()];
            assert_eq!(details.iter().filter(|&&present| present).count(), 1);
        }
        let entity = EntityRef::Unit(unit);
        assert!(offered.iter().any(|option| option.source == ChoiceSource::Realm { entity }));
    }

    #[test]
    fn a_config_refuses_unknown_fields_and_takes_event_rules() {
        let mut wire = serde_json::to_value(config()).unwrap();
        wire["tournament"] = json!({ "second_player_look": true });
        let parsed: MatchConfig = from_value(wire.clone()).unwrap();
        assert!(GameConfig::from(parsed).tournament.second_player_look);
        wire["firstPlayer"] = json!(1);
        assert!(from_value::<MatchConfig>(wire).is_err());
    }

    #[test]
    fn a_route_is_built_one_destination_at_a_time() {
        let (state, unit) = board("Cloud Spirit");
        let mut game = Match::host(Session::from_study_state(state));
        let first = game.steps(Player::P0, unit, MovePath::default()).unwrap();
        let step = first.iter().find(|step| step.destination.is_some_and(|at| at.sq == 7)).unwrap();
        let choice = game.require(Player::P0).unwrap().route_choice(unit, step.path).unwrap();
        let revision = game.session.revision();
        game.accept(Player::P0, Reply { revision, choice }).unwrap();
        assert_eq!(game.session.state().units.iter().find(|u| u.id == unit).unwrap().sq, 7);
    }

    #[test]
    fn a_large_load_is_chosen_by_live_id() {
        let (mut state, carrier) = board("Beast of Burden");
        let riders: Vec<_> = (0..18)
            .map(|_| summon_token_at(&mut state, "Foot Soldier", 0, 6, Region::Surface).unwrap())
            .collect();
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            facing: 0,
            id,
            card: card_by_name("Bull Whip").unwrap(),
            owner: 0,
            controller: 0,
            sq: 6,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
        });
        let mut game = Match::host(Session::from_study_state(state));
        let decision = game.require(Player::P0).unwrap();
        let group = decision.cargo_groups().iter()
            .position(|menu| menu.carrier == carrier && menu.pickup)
            .unwrap();
        assert_eq!(decision.cargo_choice(group, &[], &[]), None);
        let choice = decision.cargo_choice(group, &[id], &riders[..2]).unwrap();
        let revision = game.session.revision();
        game.accept(Player::P0, Reply { revision, choice }).unwrap();
        let held = |unit: &u16| {
            game.session.state().units.iter().find(|u| u.id == *unit).unwrap().carried_by == Some(carrier)
        };
        assert!(riders[..2].iter().all(held));
        assert!(!riders[2..].iter().any(held));
    }

    fn deal(config: &MatchConfig) -> Result<GameConfig, String> {
        let wire = serde_json::to_value(config).unwrap();
        let config = serde_json::from_value::<MatchConfig>(wire).map_err(|e| e.to_string())?;
        let config = GameConfig::from(config);
        Session::new(config.clone()).map(|_| config).map_err(|e| e.to_string())
    }

    #[test]
    fn a_marked_card_keeps_its_mark_in_every_deck_field() {
        let map = card_by_name("Treasure Map [X=B2]").unwrap();
        let id = card_by_name_js("Treasure Map [X=B2]").unwrap();
        let wire = serde_json::to_value(map).unwrap();
        assert_eq!((&wire[0], &wire[1]), (&json!(id), &json!(0)));
        assert_eq!(serde_json::to_value(card_by_name("Grey Wolves")).unwrap(), json!(card_by_name_js("Grey Wolves")));

        let mut marked = config();
        marked.decks[0].spellbook[59] = map;
        let dealt = deal(&marked).unwrap();
        assert_eq!(dealt.decks[0].spellbook[59].registered().to_string(), "Treasure Map [X=B2]");
    }

    #[test]
    fn a_card_state_that_rust_refuses_is_refused_from_javascript() {
        let dragonlord = || {
            let mut config = config();
            config.decks[0].avatar = card_by_name("Dragonlord").unwrap();
            config.decks[0].atlas = [
                "Autumn Bloom", "Blessed Village", "Common Village", "Hillside Chapel",
                "Humble Village", "Hunter's Lodge", "Valley", "Simple Village",
            ].iter().cycle().take(30).map(|name| card_by_name(name).unwrap()).collect();
            config.references[0] = card_by_name("Ignis Rex");
            config
        };
        deal(&dragonlord()).unwrap();
        let dragon = card_by_name_js("Ignis Rex").unwrap();
        for state in [json!([dragon, 1, 0]), json!([dragon, 0, 7])] {
            let mut config = dragonlord();
            config.references[0] = Some(serde_json::from_value(state).unwrap());
            assert!(deal(&config).unwrap_err().contains("cannot carry marks"));
        }
        let map = card_by_name_js("Treasure Map").unwrap();
        let wolves = card_by_name_js("Grey Wolves").unwrap();
        let mark = serde_json::to_value(card_by_name("Treasure Map [X=B2]")).unwrap()[2].clone();
        for card in [json!(map), json!([map, 1, mark]), json!([wolves, 0, mark]), json!([wolves, 1, 0]), json!(u16::MAX)] {
            let card = serde_json::from_value::<CardId>(card).unwrap();
            let mut in_pile = config();
            in_pile.decks[0].spellbook[59] = card;
            assert!(deal(&in_pile).is_err());
            let mut as_avatar = config();
            as_avatar.decks[1].avatar = card;
            assert!(deal(&as_avatar).is_err());
            let mut as_reference = dragonlord();
            as_reference.references[0] = Some(card);
            assert!(deal(&as_reference).is_err());
        }
        for malformed in [json!([map, 0, 21]), json!([map, 0]), json!([map, 0, 1, 1]), json!(-1), json!("Treasure Map")] {
            assert!(serde_json::from_value::<CardId>(malformed).is_err());
        }
    }
}
