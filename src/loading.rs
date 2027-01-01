//! Picking up or dropping cargo. One action names a limited number of cards, so a larger load
//! takes several actions. Nothing moves until the player has chosen all of it.

use crate::actions::CargoGroup;
use crate::effects::{ScriptRegistry, TraceHit};
use crate::engine::{Action, Picks, PromptReply, check_state_based_with};
use crate::state::{GameState, PlayerId};

/// A load whose last action had no room for the rest of the cargo.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Loading {
    pub(crate) player: PlayerId,
    pub(crate) carrier: u16,
    pub(crate) pickup: bool,
    chosen: Vec<u16>,
}

impl Loading {
    /// The cargo that can still join this load.
    pub(crate) fn rest<'a>(&self, state: &'a GameState) -> Option<CargoGroup<'a>> {
        CargoGroup::of(state, &state.live_unit(self.carrier)?, self.pickup)?.without(&self.chosen)
    }

    /// Choose more cargo, and finish unless the action was full and other cargo still fits.
    fn add<const TRACE: bool, R: ScriptRegistry>(
        mut self, state: &mut GameState, cargo: &[u16], registry: &R, trace: &mut Vec<TraceHit>,
    ) -> Result<(), &'static str> {
        self.rest(state).ok_or("no cargo to move")?.check(cargo)?;
        self.chosen.extend_from_slice(cargo);
        if cargo.len() == Picks::CAPACITY && self.rest(state).is_some() {
            state.loading = Some(Box::new(self));
            return Ok(());
        }
        self.finish::<TRACE, R>(state, registry, trace)
    }

    fn finish<const TRACE: bool, R: ScriptRegistry>(
        mut self, state: &mut GameState, registry: &R, trace: &mut Vec<TraceHit>,
    ) -> Result<(), &'static str> {
        state.loading = None;
        self.chosen.sort_unstable();
        let index = state.unit_index(self.carrier).ok_or("no unit")?;
        let moves = if self.pickup {
            crate::catalog::special_actions::pull_cargo(state, index, &self.chosen)
        } else {
            None
        };
        crate::ecs::attachment::plan_cargo(state, index, &self.chosen, self.pickup)
            .map_err(|_| "invalid cargo attachment")?
            .commit();
        if self.pickup {
            crate::catalog::equipment_rules::on_picked_up(state, self.player, &self.chosen);
        }
        match moves {
            Some(moves) => crate::catalog::cage::Arrivals::new(moves).resume::<TRACE, R>(state, registry, trace),
            None => check_state_based_with::<TRACE, R>(state, registry, trace),
        }
        Ok(())
    }
}

/// The carrier, the cargo and whether it is picked up.
fn named(state: &GameState, action: Action) -> Result<(u16, Picks, bool), &'static str> {
    match action {
        Action::PickUp { unit_id, artifact_id } | Action::Drop { unit_id, artifact_id } => {
            let artifact = state.artifacts.iter().any(|artifact| artifact.id == artifact_id);
            let cargo = Picks::new(&[artifact_id]).filter(|_| artifact).ok_or("no artifact")?;
            Ok((unit_id, cargo, matches!(action, Action::PickUp { .. })))
        }
        Action::PickUpCargo { unit_id, cargo } | Action::DropCargo { unit_id, cargo } => match *cargo {
            [] => Err("choose the cargo to move"),
            [id] if state.unit_index(id).is_none() => Err("a single artifact has its own action"),
            _ => Ok((unit_id, cargo, matches!(action, Action::PickUpCargo { .. }))),
        },
        _ => Err("finish choosing the cargo"),
    }
}

/// Start a load during the Main Phase.
pub(crate) fn begin<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState, player: PlayerId, action: Action, registry: &R, trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let (carrier, cargo, pickup) = named(state, action)?;
    if state.live_unit(carrier).ok_or("no unit")?.controller != player {
        return Err("unit not controlled by this player");
    }
    Loading { player, carrier, pickup, chosen: Vec::new() }.add::<TRACE, R>(state, &cargo, registry, trace)
}

/// Extend or finish the open load.
pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState, PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let loading = state.loading.as_deref().ok_or("no load pending")?.clone();
    if player != loading.player {
        return Err("another player chooses the cargo");
    }
    if action == Action::FinishSelection {
        return loading.finish::<TRACE, R>(state, registry, trace);
    }
    let (carrier, cargo, pickup) = named(state, action)?;
    if (carrier, pickup) != (loading.carrier, loading.pickup) {
        return Err("finish choosing the cargo");
    }
    loading.add::<TRACE, R>(state, &cargo, registry, trace)
}
