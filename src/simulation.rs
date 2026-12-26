//! Policy-independent match execution. Only the rules engine commits actions.
//! Callers supply both seats' decisions and may observe committed transitions.
#![deny(missing_docs)]
use crate::effects::{ScriptRegistry, TraceHit};
use crate::engine::{Action, apply_action_with};
use crate::state::{GameFormat, GameState, Phase, PlayerId};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Default number of consecutive idle rounds used at the action limit.
pub const DEFAULT_DRAW_PASS_ROUNDS: u16 = 8;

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
    pub fn validate(self, state: &GameState) -> Result<u16, &'static str> {
        if state.format != self.format {
            return Err("simulation format differs from deal");
        }
        u16::try_from(self.action_cap).map_err(|_| "simulation action cap exceeds 65535")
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
    pub winner: Option<PlayerId>,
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
    pub blocked: Option<(Action, &'static str)>,
}

/// Run a fresh deal. The decision callback borrows reusable buffers for the
/// offered actions, preview state and trace. The observer sees committed actions
/// only. These callbacks have full information, including both players' hands.
/// Both opening commits reach the observer but are excluded from the cap.
/// The offer slice is policy-supplied and may be empty.
///
/// # Panics
/// Requires a fresh deal and limits accepted by [GameLimits::validate].
pub fn run<const TRACK: bool, R: ScriptRegistry>(
    mut state: GameState,
    limits: GameLimits,
    registry: &R,
    mut opening: impl FnMut(&GameState, PlayerId) -> Action,
    mut choose: impl FnMut(
        u16,
        &GameState,
        PlayerId,
        &mut Vec<Action>,
        &mut GameState,
        &mut Vec<TraceHit>,
    ) -> Action,
    mut observer: impl FnMut(&GameState, PlayerId, Action, &GameState, &[TraceHit], &[Action]),
) -> GameOutcome {
    assert_eq!(state.phase, Phase::Mulligan);
    let cap = limits.validate(&state).expect("invalid game limits");
    let mut scratch = state.clone();
    let mut legal = Vec::with_capacity(64);
    let mut trace = Vec::new();
    let mut actions = 0u16;
    let mut blocked = None;
    let mut idle = DrawPass::default();
    let min_idle_turns = u32::from(limits.draw_pass_rounds) * 2;

    let mut commit = |state: &mut GameState,
                      scratch: &mut GameState,
                      player,
                      action,
                      trace: &mut Vec<TraceHit>,
                      legal: &[Action]| {
        if TRACK {
            scratch.clone_from(state);
            trace.clear();
        }
        let result = apply_action_with::<TRACK, R>(state, player, action, registry, trace);
        if TRACK && result.is_ok() {
            observer(scratch, player, action, state, trace, legal);
        }
        result
    };

    for pid in 0..2u8 {
        let action = opening(&state, pid);
        if let Err(reason) = commit(&mut state, &mut scratch, pid, action, &mut trace, &legal) {
            blocked = Some((action, reason));
            break;
        }
    }

    while blocked.is_none() && state.phase != Phase::Over && actions < cap
    {
        let player = state.action_player();
        legal.clear();
        let action = choose(
            actions,
            &state,
            player,
            &mut legal,
            &mut scratch,
            &mut trace,
        );
        // Only the normal turn draw is idle. The same reply can advance a
        // spell or a nested trigger, which interrupts a draw-pass streak.
        let effect_draw = min_idle_turns != 0 && matches!(action, Action::DrawChoice { .. })
            && state.has_pending_response();
        let before_pass =
            (min_idle_turns != 0 && !idle.played && matches!(action, Action::EndTurn))
                .then(|| PassPosition::of(&state));
        if let Err(reason) = commit(&mut state, &mut scratch, player, action, &mut trace, &legal) {
            // Repeating a rejected decision cannot advance a deterministic game.
            blocked = Some((action, reason));
            break;
        }
        if min_idle_turns != 0 {
            let progressed = effect_draw || before_pass.is_some_and(|before| before.progressed(&state));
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
    GameOutcome {
        winner: state.winner,
        end,
        turns: state.turn,
        actions,
        p0_life,
        p1_life,
        blocked,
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
        streak.record(Action::DrawChoice { deck: DeckChoice::Atlas }, true);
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

    #[test]
    fn scripted_seats_commit_only_accepted_actions() {
        let deck = DeckSpec {
            avatar: card_by_name("Sorcerer").unwrap(),
            atlas: vec![card_by_name("Valley").unwrap(); 8],
            spellbook: vec![card_by_name("Firebolts").unwrap(); 8],
            collection: vec![],
        };
        let state = create_game_in_format([deck.clone(), deck], 11, 1, GameFormat::Constructed);
        assert!(GameLimits::from(65536).validate(&state).is_err());
        assert_eq!(GameLimits::from(65535).validate(&state), Ok(u16::MAX));
        let limited = GameLimits { format: GameFormat::Limited, ..3usize.into() };
        assert!(limited.validate(&state).is_err());
        let mut committed = Vec::new();
        let outcome = run::<true, _>(
            state,
            3usize.into(),
            &NoopRegistry,
            |_, _| Action::KeepHand,
            |index, state, player, legal, _, _| {
                assert_eq!(state.action_player(), player);
                assert!(legal.is_empty());
                crate::actions::expand_actions_into_with(
                    state,
                    player,
                    &NoopRegistry,
                    legal,
                );
                if index == 0 {
                    legal[0]
                } else {
                    Action::KeepHand
                }
            },
            |_, seat, action, _, _, legal| {
                if action != Action::KeepHand {
                    assert!(legal.contains(&action));
                }
                committed.push((seat, action));
            },
        );
        assert_eq!(
            &committed[..2],
            &[(0, Action::KeepHand), (1, Action::KeepHand)]
        );
        assert_eq!(committed.len(), 3);
        assert_eq!(committed[2].0, 1);
        assert_eq!(outcome.end, GameEnd::Blocked);
        assert_eq!(outcome.actions, 1);
    }
}
