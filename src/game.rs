//! Trusted local play. For private views and transactional replies use [crate::session].
//! Prefer [GameConfig::deal] for registered decks and [GameConfig::deal_for_study]
//! for synthetic positions. A local decision borrows the position it describes.
pub use crate::StaticScriptRegistry;
pub use crate::actions::types::*;
pub use crate::effects::{ScriptRegistry, TraceHit};
pub use crate::engine::{DeckSpec, offered_spell};
pub use crate::session::{GameConfig, SetupError};
pub use crate::state::{GameFormat, GameState, Phase, PlayerId};

use crate::{RULES, actions, engine};

/// A refusal from the trusted API. Diagnostics may reveal private information.
/// Match the variant for control flow and use Display for the full diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ActionError {
    /// Seat outside the two-player game.
    InvalidPlayer(PlayerId),
    /// The submitter does not own this decision.
    WrongPlayer(&'static str),
    /// The game is over or the current phase requires a different action.
    InvalidPhase(&'static str),
    /// The declaration does not meet targeting restrictions.
    InvalidTarget(&'static str),
    /// A mana or threshold requirement was not met.
    InsufficientResources(&'static str),
    /// The response does not match the current offer.
    InvalidChoice(&'static str),
    /// A rule-specific rejection outside the common categories.
    RuleViolation(&'static str),
}

impl ActionError {
    // Translate legacy rule diagnostics at one boundary. Unknown reasons stay intact.
    pub(crate) fn classify(reason: &'static str) -> Self {
        match reason {
            "not active player"
            | "not the responding player"
            | "not this player's shot" => Self::WrongPlayer(reason),
            "game over"
            | "must mulligan or keep"
            | "already in main phase"
            | "invalid action in main phase"
            | "resolve the opening site first"
            | "resolve the start-of-turn draw first" => Self::InvalidPhase(reason),
            "illegal spell target"
            | "declare every target"
            | "invalid target"
            | "illegal target"
            | "illegal attack" => Self::InvalidTarget(reason),
            "threshold not met"
            | "site activation threshold not met"
            | "insufficient mana"
            | "not enough mana"
            | "not enough mana for cemetery access"
            | "not enough mana to access collection"
            | "not enough mana for site activation" => Self::InsufficientResources(reason),
            "already kept"
            | "max 3 mulligan cards"
            | "invalid hand idx"
            | "choose KeepHand or one to three cards with zero padding"
            | "cannot mulligan a card twice"
            | "invalid turn interrupt response" => Self::InvalidChoice(reason),
            _ if reason.starts_with("no ") && reason.ends_with(" pending") => {
                Self::InvalidChoice(reason)
            }
            _ => Self::RuleViolation(reason),
        }
    }

    /// Original rule diagnostic for logs and low-level integrations.
    pub fn reason(self) -> &'static str {
        match self {
            Self::InvalidPlayer(_) => "invalid player",
            Self::WrongPlayer(s)
            | Self::InvalidPhase(s)
            | Self::InvalidTarget(s)
            | Self::InsufficientResources(s)
            | Self::InvalidChoice(s)
            | Self::RuleViolation(s) => s,
        }
    }
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPlayer(id) => write!(f, "invalid player {id}"),
            _ => f.write_str(self.reason()),
        }
    }
}

impl std::error::Error for ActionError {}

/// One eligible player and their resource seat. Contains no detached or redacted view.
#[derive(Clone, Copy)]
pub struct LocalDecision<'a> {
    state: &'a GameState,
    player: PlayerId,
    seat: PlayerId,
}

impl LocalDecision<'_> {
    /// Submit this ID to [GameState::apply], including during controlled turns.
    pub fn player(&self) -> PlayerId {
        self.player
    }
    /// Whose cards, resources and choices are being used.
    pub fn seat(&self) -> PlayerId {
        self.seat
    }
    /// Legal actions with built-in hooks.
    pub fn actions(&self) -> Vec<Action> {
        self.state.actions(self.player)
    }
    /// Legal actions with the same hooks you will pass to [GameState::apply_with].
    pub fn actions_with(&self, registry: &impl ScriptRegistry) -> Vec<Action> {
        self.state.actions_with(self.player, registry)
    }
}

impl GameState {
    /// Both players may answer the opening in either order. After opening there
    /// is one chooser until the game ends. Re-query after each successful action.
    pub fn pending_decisions(&self) -> impl Iterator<Item = LocalDecision<'_>> {
        (0..2).filter_map(move |player| {
            let seat = match self.phase {
                Phase::Over => return None,
                Phase::Mulligan if !self.players[usize::from(player)].kept_hand => player,
                Phase::Mulligan => return None,
                _ if self.action_player() == player => self.action_seat(),
                _ => return None,
            };
            Some(LocalDecision {
                state: self,
                player,
                seat,
            })
        })
    }

    /// Legal actions with built-in hooks. A waiting or invalid player has no offers.
    pub fn actions(&self, player: PlayerId) -> Vec<Action> {
        self.actions_with(player, &*RULES)
    }

    /// Replace the contents of a reusable action buffer using built-in hooks.
    pub fn actions_into(&self, player: PlayerId, out: &mut Vec<Action>) {
        self.actions_into_with(player, &*RULES, out)
    }

    /// Enumerate with a specific registry. Use the same registry for application.
    pub fn actions_with(&self, player: PlayerId, registry: &impl ScriptRegistry) -> Vec<Action> {
        actions::expand_actions_with(self, player, registry)
    }

    /// Replace a reusable action buffer with offers from a specific registry.
    pub fn actions_into_with(
        &self,
        player: PlayerId,
        registry: &impl ScriptRegistry,
        out: &mut Vec<Action>,
    ) {
        actions::expand_actions_into_with(self, player, registry, out)
    }

    /// Apply an offered action using built-in hooks. Trusted callers own rollback
    /// on error for all local apply methods. [crate::session::Session] handles it for hosts.
    pub fn apply(&mut self, player: PlayerId, action: Action) -> Result<(), ActionError> {
        self.apply_with(player, action, &*RULES)
    }

    /// Apply without collecting hook hits.
    pub fn apply_with(
        &mut self,
        player: PlayerId,
        action: Action,
        registry: &impl ScriptRegistry,
    ) -> Result<(), ActionError> {
        self.resolve::<false>(player, action, registry, &mut Vec::new())
    }

    /// Append hook hits to the supplied trace. Clear the buffer between actions
    /// when each action needs an independent trace.
    pub fn apply_traced(
        &mut self,
        player: PlayerId,
        action: Action,
        registry: &impl ScriptRegistry,
        trace: &mut Vec<TraceHit>,
    ) -> Result<(), ActionError> {
        self.resolve::<true>(player, action, registry, trace)
    }

    pub(crate) fn resolve<const TRACE: bool>(
        &mut self,
        player: PlayerId,
        action: Action,
        registry: &impl ScriptRegistry,
        trace: &mut Vec<TraceHit>,
    ) -> Result<(), ActionError> {
        engine::resolve_action::<TRACE, _>(self, player, action, registry, trace)
    }
}
