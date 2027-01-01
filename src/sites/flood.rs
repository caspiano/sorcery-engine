use crate::effects::{HookKind, TraceHit};
use crate::engine::Action;
use crate::grid::{ALL_SQUARES_MASK, Region};
use crate::sites::rules::{WaterAuraRule, resolve_vindictive, vindictive_reactions, water_aura_sites_for_rule};
use crate::slots::Slots;
use crate::state::{GameState, PlayerId, Unit};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct FloodChoice {
    pub controller: PlayerId,
    /// The IDs of the chosen minions.
    spared: smallvec::SmallVec<[u16; 4]>,
    used_types: u32,
}

fn candidates(state: &GameState, used_types: u32) -> impl Iterator<Item = (&Unit, u32)> {
    state
        .units
        .iter()
        .filter_map(move |unit| {
            if unit.is_avatar || crate::ecs::geometry::sites_atop(state, unit) == 0 {
                return None;
            }
            let types = state.effective_minion_types(unit);
            (types != 0 && types & used_types == 0).then_some((unit, types))
        })
}

pub(crate) fn flood_realm<const TRACE: bool>(
    state: &mut GameState,
    controller: PlayerId,
    trace: &mut Vec<TraceHit>,
) {
    let stamp = state.effect_timestamp();
    let changed = water_aura_sites_for_rule(state, ALL_SQUARES_MASK, WaterAuraRule::Flood, stamp);
    let reactions = vindictive_reactions(state, controller, changed);
    state.realm_flooded_at = Some(stamp);
    state.refresh_ongoing_effects();
    resolve_vindictive::<TRACE>(
        state,
        controller,
        &reactions,
        1,
        HookKind::SiteModified,
        trace,
    );
}

pub(crate) fn begin<const TRACE: bool>(
    state: &mut GameState,
    controller: PlayerId,
    spare_one_per_type:bool,
    trace: &mut Vec<TraceHit>,
) {
    flood_realm::<TRACE>(state, controller, trace);
    advance::<TRACE>(
        state,
        FloodChoice {
            controller,
            spared: smallvec::SmallVec::new(),
            used_types: if spare_one_per_type {0} else {u32::MAX},
        },
        trace,
    );
}

fn advance<const TRACE: bool>(
    state: &mut GameState,
    choice: FloodChoice,
    trace: &mut Vec<TraceHit>,
) {
    if candidates(state, choice.used_types).next().is_some() {
        state.flood_choice = Some(choice);
    } else {
        state.flood_choice = None;
        let water = state.terrain_masks().water;
        let spared = Slots::of(&state.units, |unit| choice.spared.contains(&unit.id));
        crate::movement::subsurface::occupants::<TRACE>(
            state,
            choice.controller,
            water,
            Region::Underwater,
            spared,
            trace,
        );
    }
}

impl FloodChoice {
    pub(crate) fn actions(&self, state: &GameState, player: PlayerId, out: &mut Vec<Action>) {
        if player == self.controller {
            out.extend(
                candidates(state, self.used_types)
                    .map(|(unit, _)| Action::ChooseUnit { unit_id: unit.id }),
            );
        }
    }

    pub(crate) fn respond<const TRACE: bool>(
        mut self,
        state: &mut GameState,
        player: PlayerId,
        action: Action,
        trace: &mut Vec<TraceHit>,
    ) -> Result<(), &'static str> {
        if player != self.controller {
            return Err("The Flood's controller chooses which minions to spare");
        }
        let Action::ChooseUnit { unit_id } = action else {
            return Err("choose a minion to spare from The Flood");
        };
        let (_, types) = candidates(state, self.used_types)
            .find(|(unit, _)| unit.id == unit_id)
            .ok_or("minion cannot be spared from The Flood")?;
        self.spared.push(unit_id);
        self.used_types |= types;
        advance::<TRACE>(state, self, trace);
        Ok(())
    }
}
