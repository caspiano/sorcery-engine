//! Reveal before checking entry legality. Only an optional summon parks a decision.
use super::{EffectEntries, EffectEntry, EntrySource, Origin};
use crate::cards::CardId;
use crate::ongoing::{minions, tribes::Filter};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::DeckChoice::Spellbook;
use crate::grid::Loc;
use crate::state::{GameState, PlayerId, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromDeck {
    Controller,
    Opponent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnMinion {
    SummonHere,
    MaySummonHere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Top,
    Bottom,
}

/// A spellbook selection awaiting a minion action.
pub struct TopSpell(FromDeck);

pub const fn reveal_top(from: FromDeck) -> TopSpell {
    TopSpell(from)
}

impl TopSpell {
    /// Non-minions stay on top unless a different destination is specified.
    pub const fn minions(self, action: OnMinion) -> RevealTop {
        RevealTop { from: self.0, minion: action, rest: Position::Top, types: None }
    }

    /// Match the printed minion types once, even when several types qualify.
    pub fn matching(self, types: impl Into<Filter>, action: OnMinion) -> RevealTop {
        self.filtered(types.into(), action)
    }

    pub const fn filtered(self, types: Filter, action: OnMinion) -> RevealTop {
        RevealTop { types: Some(types), ..self.minions(action) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevealTop {
    pub from: FromDeck,
    pub minion: OnMinion,
    pub rest: Position,
    pub types: Option<Filter>,
}

impl RevealTop {
    pub fn matches(&self, card: CardId) -> bool {
        let selector = self.types.map_or(minions(), |types| minions().filtered(types));
        selector.accepts_printed(card)
    }

    /// Only unmatched cards take this route. A declined summon still matched.
    pub const fn rest(mut self, position: Position) -> Self {
        self.rest = position;
        self
    }

    fn owner(&self, controller: PlayerId) -> PlayerId {
        match self.from {
            FromDeck::Controller => controller,
            FromDeck::Opponent => 1 - controller,
        }
    }

    pub(crate) fn available(&self, state: &GameState, unit: &Unit) -> bool {
        state.players[usize::from(self.owner(unit.controller))]
            .deck_top(Spellbook)
            .is_some()
    }

    pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        ctx: &EffectCtx,
        hook: HookKind,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let Some(source) = ctx
            .source_unit
            .and_then(|id| state.unit_index(id))
            .map(|i| state.units[i])
            .filter(Unit::is_alive)
        else {
            return;
        };
        let controller = source.controller;
        let owner = self.owner(controller);
        let seat = &mut state.players[usize::from(owner)];
        if TRACE {
            trace.push(TraceHit {
                card: ctx.source_card,
                controller,
                hook_kind: hook,
            });
        }
        let Some(card) = seat.reveal_spellbook_top() else {
            return;
        };
        if TRACE {
            trace.push(TraceHit {
                card,
                controller,
                hook_kind: HookKind::SearchReveal {
                    source: ctx.source_card,
                },
            });
        }
        if !self.matches(card) {
            if self.rest == Position::Bottom {
                seat.put_deck_top_on_bottom(Spellbook);
            }
            return;
        }
        let revealed = Revealed {
            owner,
            card,
            ability: ctx.source_card,
        };
        match self.minion {
            OnMinion::MaySummonHere => {
                if revealed.can_enter(state, &source) {
                    crate::catalog::minion_drags::offer_revealed(state, &source, revealed);
                }
            }
            OnMinion::SummonHere => revealed.summon::<TRACE, R>(state, &source, registry, trace),
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Revealed {
    owner: PlayerId,
    card: CardId,
    ability: CardId,
}

impl Revealed {
    pub(crate) fn can_enter(self, state: &GameState, source: &Unit) -> bool {
        let dest = Loc {
            sq: source.sq,
            region: source.region,
        };
        state.players[usize::from(self.owner)].deck_top(Spellbook) == Some(self.card)
            && state.remaining_unit_slots() > 0
            && crate::casting::minion::can_attempt_fixed_summon(state, self.card, dest)
    }

    pub(crate) fn summon<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        source: &Unit,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let seat = &mut state.players[usize::from(self.owner)];
        if seat.deck_top(Spellbook) != Some(self.card) {
            return;
        }
        seat.take_spellbook_top();
        let dest = Loc {
            sq: source.sq,
            region: source.region,
        };
        let ctx = EffectCtx {
            source_card: self.ability,
            source_unit: Some(source.id),
            controller: source.controller,
            sq: dest.sq,
            region: dest.region,
            target_unit: None,
            target_sq: None,
        };
        let entry = EffectEntry::new(
            state,
            Origin::Spellbook,
            self.card,
            self.owner,
            source.controller,
            dest,
        );
        EffectEntries::new(EntrySource::Effect(ctx), [entry])
            .resume::<TRACE, R>(state, registry, trace);
    }
}
