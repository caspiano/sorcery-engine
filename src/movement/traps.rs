//! Traps that resolve through unit or site relocation.

use crate::cards::CardId;
use crate::ecs::geometry;
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::grid::bit;
use crate::state::{GameState, Site};

pub use crate::generated_rule_permissions::MovementTrap;
impl MovementTrap {
    pub(crate) fn for_card(card: CardId) -> Option<Self> {
        card.movement_trap()
    }

    pub(crate) fn mana(self) -> u8 {
        match self {
            Self::FlingAtopUnit{mana,..} | Self::ExchangeSites{mana,..} | Self::SweepSurface{mana,..} => mana,
        }
    }

    pub(crate) fn choices(
        self,
        state: &GameState,
        site: &Site,
        mut add: impl FnMut(Option<u8>, Option<u16>),
    ) {
        let mut any = false;
        match self {
            Self::FlingAtopUnit{..} => unreachable!("flight offers explicit paths"),
            Self::ExchangeSites{diagonal,..} => {
                for sq in geometry::squares(crate::movement::site::exchange_destinations(state, site,diagonal)) {
                    add(Some(sq), None);
                    any = true;
                }
            }
            Self::SweepSurface{..} => {}
        }
        if !any {
            add(None, None);
        }
    }

    pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        ctx: &EffectCtx,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if let Self::SweepSurface{forward,..}=self {
            crate::catalog::avalanche::start::<TRACE, R>(state, ctx, forward, registry, trace);
            return;
        }
        if matches!(self, Self::FlingAtopUnit{..}) {
            crate::traps::flight::resolve::<TRACE, R>(state, ctx, None, registry, trace);
            return;
        }
        if let Self::ExchangeSites{diagonal,..}=self
            && let Some(square) = ctx.target_sq
            && let (Some(source), Some(destination)) = (
                state.sites[usize::from(ctx.sq)],
                state.sites[usize::from(square)],
            )
            && crate::movement::site::exchange_destinations(state, &source,diagonal) & bit(square) != 0
        {
            crate::movement::site::swap_sites::<TRACE>(
                state,
                source,
                destination,
                ctx.controller,
                trace,
            );
        }
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
    }
}
