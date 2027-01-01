//! Trusted local play. For private views and transactional replies use [crate::session].
//! Prefer [GameConfig::deal] for registered decks and [GameConfig::deal_for_study]
//! for synthetic positions. A pending decision borrows the position it describes.
pub use crate::StaticScriptRegistry;
pub use crate::actions::types::*;
pub use crate::actions::{CargoGroup, GroupedActions};
pub use crate::effects::{ScriptRegistry, TraceHit};
pub use crate::engine::{DeckSpec, offered_spell};
pub use crate::session::{GameConfig, SetupError};
pub use crate::ecs::world::Player;
pub use crate::state::{GameFormat, GameState, Phase, TournamentRules};
/// The rows and values that [GameState] and [Action] hold.
pub use crate::state::{
    Artifact, Aura, Foundation, HandBacks, KnownDeckEnds, Mutation, PlayerId, PlayerState, Site, Unit,
};
pub use crate::ecs::world::{ArtifactId, AuraId, Entity, EntityId, Location, Realm, Square, UnitId};
pub use crate::stackvec::{StackVec, StackVecError};

use crate::{RULES, actions, engine};

/// What a custom [ScriptRegistry] returns and receives.
pub mod hooks {
    pub use crate::effects::{
        AbilityChoices, ArtifactHookFn, CatalogAbility, EffectCtx, HookFn, HookKind, NativeCast, NativeDeathrite, NativeEndOfTurn,
        NoopRegistry, ScriptRegistry, SiteMovementDamage, SiteMovementHook, TraceHit, TrapAbility,
        TrapChoices, TrapDamage, TrapEffect, TrapLocationEffect, TrapLocations, UnitAbility,
    };
    pub use crate::generated_rule_permissions::MovementTrap;
}

/// A refusal from the trusted API. Diagnostics may reveal private information.
/// Match the variant for control flow and use Display for the full diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ActionError {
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
    /// Original rule diagnostic for logs and low-level integrations.
    pub fn reason(self) -> &'static str {
        match self {
            Self::WrongPlayer(s)
            | Self::InvalidPhase(s)
            | Self::InvalidTarget(s)
            | Self::InsufficientResources(s)
            | Self::InvalidChoice(s)
            | Self::RuleViolation(s) => s,
        }
    }
}

// Uncategorised rule-specific refusals retain their original diagnostic.
impl From<&'static str> for ActionError {
    fn from(reason: &'static str) -> Self {
        Self::RuleViolation(reason)
    }
}

impl std::fmt::Display for ActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason())
    }
}

impl std::error::Error for ActionError {}

/// One eligible player and their resource seat in trusted local play, from
/// [GameState::pending_decisions]. It redacts nothing. For a request that a
/// remote player answers use [crate::session::Decision].
#[derive(Clone, Copy)]
pub struct PendingDecision<'a> {
    state: &'a GameState,
    player: Player,
    seat: Player,
}

impl PendingDecision<'_> {
    /// Submit this ID to [GameState::apply], including during controlled turns.
    pub fn player(&self) -> Player {
        self.player
    }
    /// Whose cards, resources and choices are being used.
    pub fn seat(&self) -> Player {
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
    pub(crate) fn validate_chooser(&self, player: PlayerId) -> Result<(), ActionError> {
        match self.phase {
            Phase::Over => Err(ActionError::InvalidPhase("game over")),
            Phase::Mulligan if self.players[usize::from(player)].kept_hand =>
                Err(ActionError::InvalidChoice("already kept")),
            Phase::Mulligan => Ok(()),
            _ if self.action_player() != player => Err(ActionError::WrongPlayer(
                if self.turn_controlled { "controlled seat cannot submit decisions" }
                else if self.death_flow.is_some() && self.action_seat() == self.active_player { "waiting for the active player" }
                else if self.has_pending_response() { "not the responding player" }
                else { "not active player" }
            )),
            _ => Ok(()),
        }
    }

    /// Both players may answer the opening in either order. After opening there
    /// is one chooser until the game ends. Re-query after each successful action.
    pub fn pending_decisions(&self) -> impl Iterator<Item = PendingDecision<'_>> {
        [Player::P0, Player::P1].into_iter().filter_map(move |player| {
            let seat = match self.phase {
                Phase::Over => return None,
                Phase::Mulligan if !self.players[usize::from(player)].kept_hand => player,
                Phase::Mulligan => return None,
                _ if self.action_player() == u8::from(player) =>
                    Player::seated(self.action_seat()),
                _ => return None,
            };
            Some(PendingDecision {
                state: self,
                player,
                seat,
            })
        })
    }

    /// Legal actions with built-in hooks. A waiting player has no offers.
    /// Long moves list representatives for every reachable destination. Use
    /// [Self::route_extensions] to select another path to an offered destination.
    pub fn actions(&self, player: Player) -> Vec<Action> {
        self.actions_with(player, &*RULES)
    }

    /// Enumerate ordinary actions and compact cargo groups without materialising
    /// their subsets. Use [Self::actions] for the ordinary replay or policy indices.
    pub fn grouped_actions(&self, player: Player) -> GroupedActions<'_> {
        self.grouped_actions_with(player, &*RULES)
    }

    /// Compact offers with an explicit registry. Apply with that same registry.
    pub fn grouped_actions_with(
        &self,
        player: Player,
        registry: &impl ScriptRegistry,
    ) -> GroupedActions<'_> {
        actions::grouped(self, player.into(), registry)
    }

    /// Select by live ID and apply under the same borrow. The current position
    /// determines eligibility. The load can be larger than one action can name.
    pub fn apply_cargo(&mut self, player: Player, carrier: u16, pickup: bool,
        artifacts: &[u16], passengers: &[u16]) -> Result<(), ActionError> {
        self.apply_cargo_with(player, carrier, pickup, artifacts, passengers, &*RULES)
    }

    /// As [Self::apply_cargo], using the same registry for selection and execution.
    pub fn apply_cargo_with(&mut self, player: Player, carrier: u16, pickup: bool,
        artifacts: &[u16], passengers: &[u16], registry: &impl ScriptRegistry) -> Result<(), ActionError> {
        self.validate_chooser(player.into())?;
        let invalid = ActionError::InvalidChoice("invalid cargo selection");
        let mut cargo = [artifacts, passengers].concat();
        cargo.sort_unstable();
        if cargo.is_empty() || cargo.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(invalid);
        }
        // Choose each part from the same position. The whole load moves with the last one.
        let offers = self.grouped_actions_with(player, registry);
        let group = offers.cargo.iter()
            .find(|g| g.carrier() == carrier && g.is_pickup() == pickup && g.accepts(artifacts, passengers))
            .ok_or(invalid)?;
        let parts: Vec<_> = cargo.chunks(crate::engine::Picks::CAPACITY).map(|part| group.action(part)).collect();
        for part in parts {
            self.apply_with(player, part, registry)?;
        }
        if self.loading.is_some() {
            self.apply_with(player, Action::FinishSelection, registry)?;
        }
        Ok(())
    }

    /// Policy candidates in normal action order through 65,535 cargo choices.
    /// Beyond that, consider singletons and full loads. For all possible loads
    /// use [Self::grouped_actions_with].
    pub fn policy_actions_with(&self, player: Player, registry: &impl ScriptRegistry) -> Vec<Action> {
        self.policy_offers(player.into(), registry)
    }

    /// Reuse the destination buffer for [Self::policy_actions_with].
    pub fn policy_actions_into_with(&self, player: Player, registry: &impl ScriptRegistry, out: &mut Vec<Action>) {
        self.policy_offers_into(player.into(), registry, out);
    }

    /// Policy candidates for rules that address players by raw index.
    pub(crate) fn policy_offers(&self, player: PlayerId, registry: &impl ScriptRegistry) -> Vec<Action> {
        let mut out = Vec::new();
        self.policy_offers_into(player, registry, &mut out);
        out
    }

    fn policy_offers_into(&self, player: PlayerId, registry: &impl ScriptRegistry, out: &mut Vec<Action>) {
        for group in actions::adaptive(self, player, registry, out) {
            group.policy_candidates(out);
        }
    }

    /// Replace the contents of a reusable action buffer using built-in hooks.
    pub fn actions_into(&self, player: Player, out: &mut Vec<Action>) {
        self.actions_into_with(player, &*RULES, out)
    }

    /// Enumerate with a specific registry. Use the same registry for application.
    pub fn actions_with(&self, player: Player, registry: &impl ScriptRegistry) -> Vec<Action> {
        actions::expand_actions_with(self, player.into(), registry)
    }

    /// Replace a reusable action buffer with offers from a specific registry.
    pub fn actions_into_with(
        &self,
        player: Player,
        registry: &impl ScriptRegistry,
        out: &mut Vec<Action>,
    ) {
        actions::expand_actions_into_with(self, player.into(), registry, out)
    }

    /// Apply an offered action using built-in hooks.
    ///
    /// A refused action leaves a position reached through this API unchanged, so
    /// a search can try the next action on the same state. That is tested, not
    /// enforced: no copy is kept to roll back to, because that would slow every
    /// action. After an error, discard the state if you edited its fields yourself,
    /// if you used your own hook registry, or if the action panicked.
    /// [`Session`](crate::session::Session) works on a copy and always keeps the
    /// old position when it refuses. The same holds for every local apply method.
    pub fn apply(&mut self, player: Player, action: Action) -> Result<(), ActionError> {
        self.apply_with(player, action, &*RULES)
    }

    /// Apply without collecting hook hits.
    pub fn apply_with(
        &mut self,
        player: Player,
        action: Action,
        registry: &impl ScriptRegistry,
    ) -> Result<(), ActionError> {
        self.resolve::<false>(player.into(), action, registry, &mut Vec::new())
    }

    /// Append hook hits to the supplied trace. Clear the buffer between actions
    /// when each action needs an independent trace.
    pub fn apply_traced(
        &mut self,
        player: Player,
        action: Action,
        registry: &impl ScriptRegistry,
        trace: &mut Vec<TraceHit>,
    ) -> Result<(), ActionError> {
        self.resolve::<true>(player.into(), action, registry, trace)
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
