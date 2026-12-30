//! Policy-independent match execution. Only the rules engine commits actions.
//! Callers supply both seats' decisions and may observe committed transitions.
#![deny(missing_docs)]
use crate::effects::{ScriptRegistry, TraceHit};
use crate::game::{Action, ActionError};
use crate::ecs::world::Player;
use crate::state::{GameFormat, GameState, Phase};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Default number of consecutive idle rounds used at the action limit.
pub const DEFAULT_DRAW_PASS_ROUNDS: u16 = 8;

/// Invalid simulation setup, detected before any callbacks run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulationError {
    /// The opening phase has ended.
    WrongPhase {
        /// Phase of the supplied state.
        phase: Phase,
    },
    /// A seat already kept or exchanged its hand.
    OpeningCommitted {
        /// Seat whose opening decision has already been applied.
        player: Player,
    },
    /// The run budget belongs to another format.
    FormatMismatch {
        /// Format of the supplied deal.
        deal: GameFormat,
        /// Format requested by the caller.
        limits: GameFormat,
    },
    /// The action counter cannot represent the requested budget.
    ActionCapExceeded {
        /// Requested maximum number of actions.
        action_cap: usize,
    },
}

impl fmt::Display for SimulationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongPhase { phase } => {
                write!(f, "expected a fresh deal in Mulligan, found {phase:?}")
            }
            Self::OpeningCommitted { player } => write!(
                f,
                "player {player} has already committed an opening decision"
            ),
            Self::FormatMismatch { deal, limits } => {
                write!(f, "simulation format {limits:?} differs from deal {deal:?}")
            }
            Self::ActionCapExceeded { action_cap } => {
                write!(f, "simulation action cap {action_cap} exceeds 65535")
            }
        }
    }
}

impl std::error::Error for SimulationError {}

#[derive(Clone, Copy)]
/// Run budget. Converting from usize selects Constructed and the default idle threshold.
pub struct GameLimits {
    /// Must match the format already stored in the deal.
    pub format: GameFormat,
    /// Maximum accepted actions after opening, from 0 through 65,535.
    pub action_cap: usize,
    /// Consecutive idle rounds needed for [GameEnd::DrawPass]. Zero disables this classification.
    pub draw_pass_rounds: u16,
}

impl GameLimits {
    /// Check compatibility with the state's format and the public u16 counters.
    pub fn validate(self, state: &GameState) -> Result<u16, SimulationError> {
        if state.format != self.format {
            return Err(SimulationError::FormatMismatch {
                deal: state.format,
                limits: self.format,
            });
        }
        u16::try_from(self.action_cap).map_err(|_| SimulationError::ActionCapExceeded {
            action_cap: self.action_cap,
        })
    }
}

impl From<usize> for GameLimits {
    fn from(action_cap: usize) -> Self {
        Self {
            format: GameFormat::Constructed,
            action_cap,
            draw_pass_rounds: DEFAULT_DRAW_PASS_ROUNDS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// Why the runner returned. A policy limit does not imply a rules draw.
pub enum GameEnd {
    /// A winner was declared without deck exhaustion.
    Victory,
    /// The game ended through deck exhaustion.
    DeckOut,
    /// The limit was reached with a qualifying idle streak.
    DrawPass,
    /// The limit was reached without a result or a qualifying idle streak.
    ActionCap,
    /// The engine ended the game with no winner.
    RulesDraw,
    /// The policy supplied an action that the rules refused.
    Blocked,
}

impl GameEnd {
    /// Every stop reason in reporting order.
    pub const ALL: [Self; 6] = [
        Self::Victory,
        Self::DeckOut,
        Self::DrawPass,
        Self::ActionCap,
        Self::RulesDraw,
        Self::Blocked,
    ];

    /// Machine-readable lower-case label for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Victory => "victory",
            Self::DeckOut => "deck_out",
            Self::DrawPass => "draw_pass",
            Self::ActionCap => "action_cap",
            Self::RulesDraw => "rules_draw",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Privileged final counters and result of one run.
pub struct GameOutcome {
    /// Winning seat when the rules named one.
    pub winner: Option<Player>,
    /// Stop reason, including resource limits and rejected replies.
    pub end: GameEnd,
    /// Turn number at termination.
    pub turns: u16,
    /// Committed actions after opening. Excludes a refused reply.
    pub actions: u16,
    /// Seat zero avatar life, or zero if absent.
    pub p0_life: i16,
    /// Seat one avatar life, or zero if absent.
    pub p1_life: i16,
    /// Rejected policy action and engine diagnostic for [GameEnd::Blocked].
    pub blocked: Option<(Action, ActionError)>,
}

/// A seat's opportunity to keep its hand or mulligan.
pub struct Opening<'a> {
    /// Full deal, including any earlier opening commitment.
    pub state: &'a GameState,
    /// Seat making the decision.
    pub player: Player,
}

/// Policy input for one post-opening action. Mutable buffers are reused between decisions.
pub struct Decision<'a, R> {
    /// Number of committed post-opening actions.
    pub index: u16,
    /// Full state, including hidden cards.
    pub state: &'a GameState,
    /// Seat making the decision.
    pub player: Player,
    /// Same scripts used to resolve the selected action.
    pub registry: &'a R,
    /// Initially empty. Contents at return are passed to the observer.
    pub offers: &'a mut Vec<Action>,
    /// Reusable preview position. Copy the desired starting state into it before use.
    pub scratch: &'a mut GameState,
    /// Reusable hook trace for previews. Cleared before each decision.
    pub trace: &'a mut Vec<TraceHit>,
}

impl<R: ScriptRegistry> Decision<'_, R> {
    /// Replace the offer buffer with legal actions under this simulation's registry.
    pub fn legal_actions(&mut self) -> &[Action] {
        self.state.policy_actions_into_with(self.player, self.registry, self.offers);
        self.offers
    }
}

/// Privileged observer input for a successful action, including opening decisions.
pub struct Transition<'a> {
    /// State immediately before the commit.
    pub before: &'a GameState,
    /// Seat that took the action.
    pub player: Player,
    /// Accepted action.
    pub action: Action,
    /// State immediately after the commit.
    pub after: &'a GameState,
    /// Hook hits recorded during the commit.
    pub trace: &'a [TraceHit],
    /// Offers supplied by the policy. Always empty during opening.
    pub offers: &'a [Action],
}

/// Configure a match between trusted policies. All callbacks can see both hands.
/// Select a [policy](Self::policy) before calling [run](Self::run).
/// Without an [observer](Self::observer), commits skip tracing and before-state copies.
#[must_use]
pub struct Simulation<
    'a,
    R = crate::StaticScriptRegistry,
    O = fn(Opening<'_>) -> Action,
    P = (),
    F = fn(Transition<'_>),
    const TRACK: bool = false,
> {
    limits: Option<GameLimits>,
    registry: &'a R,
    opening: O,
    policy: P,
    observer: F,
}

impl Default for Simulation<'static> {
    fn default() -> Self {
        Self {
            limits: None,
            registry: &crate::RULES,
            opening: |_| Action::KeepHand,
            policy: (),
            observer: |_| {},
        }
    }
}

impl Simulation<'static> {
    /// Use built-in rules, keep both hands, and accept up to 65,535 post-opening actions
    /// in the supplied deal's format.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<R, O, F, const TRACK: bool> Simulation<'_, R, O, (), F, TRACK> {
    /// Select the registry for both offers and commits before installing the policy.
    pub fn registry<'b, S: ScriptRegistry>(
        self,
        registry: &'b S,
    ) -> Simulation<'b, S, O, (), F, TRACK> {
        Simulation {
            registry,
            limits: self.limits,
            opening: self.opening,
            policy: (),
            observer: self.observer,
        }
    }
}

impl<'a, R, O, P, F, const TRACK: bool> Simulation<'a, R, O, P, F, TRACK> {
    /// Set an explicit budget. A bare action count selects Constructed.
    pub fn limits(mut self, limits: impl Into<GameLimits>) -> Self {
        self.limits = Some(limits.into());
        self
    }

    /// Choose how each seat handles its starting hand, in seat order.
    pub fn opening<T: FnMut(Opening<'_>) -> Action>(
        self,
        opening: T,
    ) -> Simulation<'a, R, T, P, F, TRACK> {
        Simulation {
            opening,
            limits: self.limits,
            registry: self.registry,
            policy: self.policy,
            observer: self.observer,
        }
    }

    /// Supply decisions for both seats after opening.
    pub fn policy<T: FnMut(Decision<'_, R>) -> Action>(
        self,
        policy: T,
    ) -> Simulation<'a, R, O, T, F, TRACK> {
        Simulation {
            policy,
            limits: self.limits,
            registry: self.registry,
            opening: self.opening,
            observer: self.observer,
        }
    }

    /// Enable tracing and observe each committed action.
    pub fn observer<T: FnMut(Transition<'_>)>(
        self,
        observer: T,
    ) -> Simulation<'a, R, O, P, T, true> {
        Simulation {
            observer,
            limits: self.limits,
            registry: self.registry,
            opening: self.opening,
            policy: self.policy,
        }
    }
}

impl<R, O, P, F, const TRACK: bool> Simulation<'_, R, O, P, F, TRACK>
where
    R: ScriptRegistry,
    O: FnMut(Opening<'_>) -> Action,
    P: FnMut(Decision<'_, R>) -> Action,
    F: FnMut(Transition<'_>),
{
    /// Run a fresh deal. Invalid starting states and budgets fail before opening.
    /// A rejected policy move ends an otherwise valid run with [GameEnd::Blocked].
    /// Both opening commits reach the observer and consume none of the action cap.
    pub fn run(self, mut state: GameState) -> Result<GameOutcome, SimulationError> {
        let Self {
            limits,
            registry,
            mut opening,
            mut policy,
            mut observer,
        } = self;
        if state.phase != Phase::Mulligan {
            return Err(SimulationError::WrongPhase { phase: state.phase });
        }
        for player in [Player::P0, Player::P1] {
            if state.players[usize::from(player)].kept_hand {
                return Err(SimulationError::OpeningCommitted { player });
            }
        }
        let limits = limits.unwrap_or(GameLimits {
            format: state.format,
            action_cap: usize::from(u16::MAX),
            draw_pass_rounds: DEFAULT_DRAW_PASS_ROUNDS,
        });
        let cap = limits.validate(&state)?;
        let mut scratch = state.clone();
        let mut legal = Vec::with_capacity(64);
        let mut trace = Vec::new();
        let mut actions = 0u16;
        let mut blocked = None;
        let mut idle = DrawPass::default();
        let min_idle_turns = u32::from(limits.draw_pass_rounds) * 2;

        let mut commit = |state: &mut GameState,
                          scratch: &mut GameState,
                          player: Player,
                          action,
                          trace: &mut Vec<TraceHit>,
                          legal: &[Action]| {
            if TRACK {
                scratch.clone_from(state);
                trace.clear();
            }
            let result = state.resolve::<TRACK>(player.into(), action, registry, trace);
            if TRACK && result.is_ok() {
                observer(Transition {
                    before: scratch,
                    player,
                    action,
                    after: state,
                    trace,
                    offers: legal,
                });
            }
            result
        };

        for player in [Player::P0, Player::P1] {
            let action = opening(Opening {
                state: &state,
                player,
            });
            if let Err(reason) = commit(&mut state, &mut scratch, player, action, &mut trace, &legal) {
                blocked = Some((action, reason));
                break;
            }
        }

        while blocked.is_none() && state.phase != Phase::Over && actions < cap {
            let player = Player::seated(state.action_player());
            legal.clear();
            trace.clear();
            let action = policy(Decision {
                index: actions,
                state: &state,
                player,
                registry,
                offers: &mut legal,
                scratch: &mut scratch,
                trace: &mut trace,
            });
            // Only the normal turn draw is idle. The same reply can advance a
            // spell or a nested trigger, which interrupts a draw-pass streak.
            let effect_draw = min_idle_turns != 0
                && matches!(action, Action::DrawChoice { .. })
                && state.has_pending_response();
            let before_pass =
                (min_idle_turns != 0 && !idle.played && matches!(action, Action::EndTurn))
                    .then(|| PassPosition::of(&state));
            if let Err(reason) =
                commit(&mut state, &mut scratch, player, action, &mut trace, &legal)
            {
                // Repeating a rejected decision cannot advance a deterministic game.
                blocked = Some((action, reason));
                break;
            }
            if min_idle_turns != 0 {
                let progressed =
                    effect_draw || before_pass.is_some_and(|before| before.progressed(&state));
                idle.record(action, progressed);
            }
            actions += 1;
        }

        let p0_life = state.avatar_of(0).map(|u| u.life).unwrap_or(0);
        let p1_life = state.avatar_of(1).map(|u| u.life).unwrap_or(0);
        // A pass streak classifies an unresolved game at the limit. It cannot end
        // a game that would still reach a win or deck-out under the same policy.
        let end = if blocked.is_some() {
            GameEnd::Blocked
        } else if state.decked_out {
            GameEnd::DeckOut
        } else if state.winner.is_some() {
            GameEnd::Victory
        } else if state.phase == Phase::Over {
            GameEnd::RulesDraw
        } else if min_idle_turns != 0 && idle.turns >= min_idle_turns {
            GameEnd::DrawPass
        } else {
            GameEnd::ActionCap
        };
        Ok(GameOutcome {
            winner: state.winner.map(Player::seated),
            end,
            turns: state.turn,
            actions,
            p0_life,
            p1_life,
            blocked,
        })
    }
}

#[derive(Default)]
struct DrawPass {
    turns: u32,
    played: bool,
}

impl DrawPass {
    fn record(&mut self, action: Action, progressed: bool) {
        match action {
            Action::DrawChoice { .. } if !progressed => {}
            Action::EndTurn => {
                self.turns = if self.played || progressed {
                    0
                } else {
                    self.turns + 1
                };
                self.played = false;
            }
            _ => {
                self.played = true;
                self.turns = 0;
            }
        }
    }
}

struct PassPosition {
    board: u64,
    avatars: [Option<(i16, bool)>; 2],
}

impl PassPosition {
    fn of(state: &GameState) -> Self {
        let mut board = DefaultHasher::new();
        // Turn refreshes and healing by themselves do not break a draw/pass streak.
        for site in &state.sites {
            site.map(|s| {
                (
                    s.card.0,
                    s.controller,
                    s.is_rubble,
                    s.flooded_at,
                    s.standing_wave_at,
                    s.silenced,
                    s.ward,
                    s.face_down.is_some(),
                )
            })
            .hash(&mut board);
        }
        for u in &state.units {
            (
                u.id,
                u.card.0,
                u.controller,
                u.sq,
                u.region as u8,
                (u.is_disabled(), u.skip_untap, u.lives_spent()),
                u.ward,
                u.silenced,
                u.stealth,
                u.power_mod,
                u.extra_keywords.0,
                u.carried_by,
            )
                .hash(&mut board);
        }
        for a in &state.artifacts {
            (
                a.id,
                a.card.0,
                a.controller,
                a.sq,
                a.region as u8,
                a.carried_by,
                a.facing,
            )
                .hash(&mut board);
        }
        for a in &state.auras {
            (a.id, a.card.0, a.controller, a.sq_mask).hash(&mut board);
        }
        Self {
            board: board.finish(),
            avatars: [0, 1].map(|player| state.avatar_of(player).map(|a| (a.life, a.deaths_door))),
        }
    }

    fn progressed(self, state: &GameState) -> bool {
        let after = Self::of(state);
        self.board != after.board
            || self
                .avatars
                .into_iter()
                .zip(after.avatars)
                .any(|(before, after)| match (before, after) {
                    (Some((life, door)), Some((next_life, next_door))) => {
                        next_life < life || door != next_door
                    }
                    _ => before != after,
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_by_name;
    use crate::effects::NoopRegistry;
    use crate::engine::{DeckChoice, DeckSpec, create_game_in_format};

    #[test]
    fn draw_pass_streak_counts_both_turns_and_resets_on_play_or_progress() {
        let mut streak = DrawPass::default();
        for _ in 0..4 {
            streak.record(
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
                false,
            );
            streak.record(Action::EndTurn, false);
        }
        assert_eq!(streak.turns, 4);
        streak.record(
            Action::DrawChoice {
                deck: DeckChoice::Atlas,
            },
            true,
        );
        streak.record(Action::EndTurn, false);
        assert_eq!(streak.turns, 0);
        streak.record(Action::EndTurn, false);
        streak.record(Action::AvatarDrawSite, false);
        streak.record(Action::EndTurn, false);
        assert_eq!(streak.turns, 0);
        streak.record(Action::EndTurn, false);
        streak.record(Action::EndTurn, true);
        assert_eq!(streak.turns, 0);
    }

    fn deal() -> GameState {
        let deck = DeckSpec {
            avatar: card_by_name("Sorcerer").unwrap(),
            atlas: vec![card_by_name("Valley").unwrap(); 8],
            spellbook: vec![card_by_name("Firebolts").unwrap(); 8],
            collection: vec![],
        };
        create_game_in_format([deck.clone(), deck], 11, 1, GameFormat::Constructed)
    }

    #[test]
    fn setup_errors_precede_callbacks() {
        let run = |state, limits: GameLimits| {
            Simulation::new()
                .limits(limits)
                .opening(|_| panic!("invalid setup must not reach opening"))
                .policy(|_| panic!("invalid setup must not reach policy"))
                .observer(|_| panic!("invalid setup must not reach observer"))
                .run(state)
        };
        let state = deal();
        assert_eq!(GameLimits::from(65535).validate(&state), Ok(u16::MAX));
        assert_eq!(
            run(state, GameLimits::from(65536)),
            Err(SimulationError::ActionCapExceeded { action_cap: 65536 })
        );
        let limited = GameLimits {
            format: GameFormat::Limited,
            ..3usize.into()
        };
        assert_eq!(
            run(deal(), limited),
            Err(SimulationError::FormatMismatch {
                deal: GameFormat::Constructed,
                limits: GameFormat::Limited,
            })
        );
        for player in [Player::P0, Player::P1] {
            let mut partial = deal();
            partial.apply(player, Action::KeepHand).unwrap();
            assert_eq!(
                run(partial, 0usize.into()),
                Err(SimulationError::OpeningCommitted { player })
            );
        }
        let mut begun = deal();
        begun.apply(Player::P0, Action::KeepHand).unwrap();
        begun.apply(Player::P1, Action::KeepHand).unwrap();
        let phase = begun.phase;
        assert_eq!(
            run(begun, 0usize.into()),
            Err(SimulationError::WrongPhase { phase })
        );
    }

    #[test]
    fn zero_cap_keeps_both_hands_without_calling_policy() {
        let mut seats = Vec::new();
        let outcome = Simulation::new()
            .limits(0usize)
            .policy(|_| panic!("no post-opening budget"))
            .observer(|event| {
                let seat = usize::from(event.player);
                assert!(!event.before.players[seat].kept_hand);
                assert!(event.after.players[seat].kept_hand);
                assert_eq!(event.action, Action::KeepHand);
                assert!(event.offers.is_empty());
                seats.push(event.player);
            })
            .run(deal())
            .unwrap();
        assert_eq!(seats, [Player::P0, Player::P1]);
        assert_eq!(outcome.actions, 0);
        assert_eq!(outcome.end, GameEnd::ActionCap);
    }

    #[test]
    fn built_in_policy_offers_and_outcome_are_independent_of_tracking() {
        let policy = |mut decision: Decision<'_, crate::StaticScriptRegistry>| {
            let expected = decision.state.actions(decision.player);
            assert_eq!(decision.legal_actions(), expected);
            expected[0]
        };
        let simulation = || Simulation::new().limits(4usize).policy(policy);
        let fast = simulation().run(deal()).unwrap();
        let tracked = simulation().observer(|_| {}).run(deal()).unwrap();
        assert_eq!(fast, tracked);
        assert_eq!(fast.actions, 4);
    }

    #[test]
    fn scripted_seats_commit_only_accepted_actions() {
        let mut committed = Vec::new();
        let outcome = Simulation::new()
            .limits(3usize)
            .registry(&NoopRegistry)
            .opening(|seat| {
                assert_eq!(seat.state.phase, Phase::Mulligan);
                assert_eq!(seat.state.players[0].kept_hand, seat.player == Player::P1);
                Action::KeepHand
            })
            .policy(|mut turn| {
                assert_eq!(turn.state.action_player(), u8::from(turn.player));
                assert!(turn.offers.is_empty());
                assert!(turn.trace.is_empty());
                if turn.index == 0 {
                    turn.legal_actions()[0]
                } else {
                    Action::KeepHand
                }
            })
            .observer(|event| {
                if event.action != Action::KeepHand {
                    assert!(event.offers.contains(&event.action));
                }
                committed.push((event.player, event.action));
            })
            .run(deal())
            .unwrap();
        assert_eq!(
            &committed[..2],
            &[(Player::P0, Action::KeepHand), (Player::P1, Action::KeepHand)]
        );
        assert_eq!(committed.len(), 3);
        assert_eq!(committed[2].0, Player::P1);
        assert_eq!(outcome.end, GameEnd::Blocked);
        assert_eq!(outcome.actions, 1);
        assert!(matches!(outcome.blocked, Some((Action::KeepHand, _))));
    }
}
