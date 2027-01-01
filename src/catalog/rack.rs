//! The Rack expands an Avatar's occupied footprint after its bearer strikes.
use crate::ecs::{
    access::{AccessPayload, AccessPrompt},
    geometry,
    interrupt::Window,
};
use crate::effects::{ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, check_state_based_with};
use crate::grid::{Loc, Region, TerrainMasks, bit};
use crate::state::{GameState, Phase, PlayerId, Unit};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Stretch {
    source: crate::cards::CardId,
    life: i16,
    player: PlayerId,
    avatar: u16,
}

pub(crate) fn capture(state: &GameState, striker: u16, victim: u16, out: &mut Vec<Stretch>) {
    // The strike comes from a unit, but the stretch and the life loss come from the artifact.
    if !state.unit_index(victim).map(|index| &state.units[index])
        .is_some_and(|unit| unit.is_avatar && !state.avatar_protected_from_non_unit(unit.controller))
    {
        return;
    }
    for artifact in &state.artifacts {
        if artifact.carried_by == Some(striker)
            && let Some(crate::generated_rule_permissions::RelicEvent::StretchStruckAvatar{life_per_location})=artifact.card.relic_event()
            && !state.artifact_silenced_by_acid_rain(artifact)
            && let Some(player) = state.artifact_controller(artifact)
        {
            out.push(Stretch {
                source: artifact.card,
                life: life_per_location,
                player,
                avatar: victim,
            });
        }
    }
}

fn stretch_shape(
    state: &GameState,
    unit: &Unit,
    at: Loc,
    terrain: TerrainMasks,
) -> Option<geometry::Footprint> {
    if !unit.is_avatar
        || at.region != Region::Surface
        || usize::from(at.sq) >= crate::grid::NUM_SQUARES
        || terrain.locations(at.region) & bit(at.sq) == 0
        || (terrain.three_power_entry_bans & bit(at.sq) != 0 && state.meets_entry_limit(unit))
        || crate::catalog::sites_auras::sphere_blocks_entry(state, unit, bit(at.sq))
        || !geometry::locations(state, unit).any(|part| {
            part.region == at.region
                && crate::grid::adjacent_mask(part.sq, terrain.wrap) & bit(at.sq) != 0
        })
    {
        return None;
    }
    geometry::stretched(unit, at.sq, terrain.wrap)
}

impl AccessPayload for Stretch {
    fn source(self, _: &GameState) -> Option<crate::cards::CardId> {
        Some(self.source)
    }

    fn player(self) -> PlayerId {
        self.player
    }

    fn actions(self, state: &GameState, _: PlayerId, mut offer: impl FnMut(Action)) {
        let Some(index) = state.unit_index(self.avatar) else {
            return;
        };
        let avatar = &state.units[index];
        let terrain = state.terrain_masks();
        for sq in geometry::squares(
            terrain.locations(Region::Surface) & !geometry::occupied_squares(avatar),
        ) {
            let at = Loc {
                sq,
                region: Region::Surface,
            };
            if stretch_shape(state, avatar, at, terrain).is_some() {
                offer(Action::ChooseEntityAt {
                    entity_id: self.avatar,
                    at,
                });
            }
        }
    }
}

fn lose_life(state: &mut GameState, avatar: u16, life:i16) {
    if state.phase != Phase::Over
        && let Some(avatar) = state.unit_index(avatar).map(|slot| state.units[slot])
    {
        crate::effects::lose_avatar_life(
            state,
            avatar.controller,
            life.saturating_mul(geometry::locations(state, &avatar).count() as i16),
        );
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
struct Expansion {
    life:i16,
    avatar: u16,
    site_entry: Option<crate::movement::RelocationHooks>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Rack {
    remaining: Vec<Stretch>,
    pub(crate) choice: Option<AccessPrompt<Stretch>>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    expansion: Option<Expansion>,
    after: AfterStrike,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    parent: Option<Box<Rack>>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum AfterStrike {
    Fight(Box<crate::combat::Continuation>),
    Ranged(Box<crate::combat::projectile::Projectile>),
    Spell(crate::unit_magic::FinalZone),
    Sequence,
    CastReaction,
    AuraExpiry(u16),
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    strikes: Vec<Stretch>,
    after: AfterStrike,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    queue(state, strikes, after);
    resume::<TRACE, R>(state, registry, trace);
}

pub(crate) fn settle_then_start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    strikes: Vec<Stretch>,
    after: AfterStrike,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    queue(state, strikes, after);
    check_state_based_with::<TRACE, R>(state, registry, trace);
    resume::<TRACE, R>(state, registry, trace);
}

fn queue(state: &mut GameState, mut strikes: Vec<Stretch>, after: AfterStrike) {
    // Pop in non-active then active player order.
    strikes.sort_by_key(|strike| strike.player != state.active_player);
    let parent = state.rack.take();
    state.rack = Some(Box::new(Rack {
        remaining: strikes,
        choice: None,
        expansion: None,
        after,
        parent,
    }));
}

pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if state.rack.is_none()
        || state.phase == Phase::Over
        || state.death_flow.is_some()
        || crate::resolution::death::local_caller_pending(state)
        || Window::pending(state).is_some()
    {
        return;
    }
    if let Some(mut expansion) = state.rack.as_mut().and_then(|rack| rack.expansion.take()) {
        if let Some(entry) = expansion.site_entry.as_mut() {
            if entry.advance::<TRACE, R>(state, registry, trace) {
                state.rack.as_mut().expect("Rack expansion").expansion = Some(expansion);
                if crate::resolution::death::executing_wave(state) {
                    crate::resolution::death::suspend_step(state, crate::resolution::death::Continuation::RackExpansion);
                }
                return;
            }
            expansion.site_entry = None;
            if crate::resolution::death::wait_for_arrival(state) {
                state.rack.as_mut().expect("Rack expansion").expansion = Some(expansion);
                return;
            }
        }
        lose_life(state, expansion.avatar, expansion.life);
        check_state_based_with::<TRACE, R>(state, registry, trace);
        if state.phase == Phase::Over || state.death_flow.is_some() {
            return;
        }
    }
    let Some(mut rack) = state.rack.take() else {
        return;
    };
    while let Some(stretch) = rack.remaining.pop() {
        let mut available = false;
        stretch.actions(state, stretch.player, |_| available = true);
        if available {
            rack.choice = Some(AccessPrompt::new(state, stretch));
            state.rack = Some(rack);
            return;
        }
        lose_life(state, stretch.avatar, stretch.life);
    }
    state.rack = rack.parent;
    match rack.after {
        AfterStrike::Fight(after) => after.resume::<TRACE, R>(state, registry, trace),
        AfterStrike::Ranged(projectile) => {
            debug_assert!(state.projectile.is_none());
            state.projectile = Some(*projectile);
            crate::combat::projectile::resume::<TRACE, R>(state, registry, trace);
        }
        AfterStrike::Spell(zone) => zone.transfer(state),
        AfterStrike::Sequence => {} // The parked run resumes when no choices remain.
        AfterStrike::CastReaction => {
            crate::casting::reactions::resume::<TRACE, R>(state, registry, trace)
        }
        AfterStrike::AuraExpiry(aura) => crate::turn::aura::remove(state, aura),
    }
}

pub(crate) fn waiting_on_cast_reaction(state: &GameState) -> bool {
    state
        .rack
        .as_ref()
        .is_some_and(|rack| matches!(rack.after, AfterStrike::CastReaction))
}

pub(crate) fn cancel(state: &mut GameState) {
    while let Some(rack) = state.rack.take() {
        state.rack = rack.parent;
        match rack.after {
            AfterStrike::Spell(zone) => zone.transfer(state),
            AfterStrike::Fight(after) => after.finish_canceled(state),
            AfterStrike::AuraExpiry(aura) => crate::turn::aura::remove(state, aura),
            AfterStrike::Ranged(_) | AfterStrike::CastReaction | AfterStrike::Sequence => {}
        }
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let Action::ChooseEntityAt { entity_id: avatar, at } = action else {
        return Err("choose a location for The Rack");
    };
    let index = state.unit_index(avatar).ok_or("missing Avatar")?;
    let shape = stretch_shape(state, &state.units[index], at, state.terrain_masks())
        .ok_or("illegal Rack stretch")?;
    let rack = state.rack.as_mut().expect("pending Rack stretch");
    let life=rack.choice.as_ref().ok_or("missing expansion")?.payload().life;
    AccessPrompt::complete(&mut rack.choice, player, action, "illegal Rack stretch")?;
    state.units[index].footprint = Some(shape);
    state.refresh_ongoing_effects();
    // Expansion enters ground at the new portion without moving old portions.
    let site_entry = crate::movement::RelocationHooks::for_site_entry(state, avatar, at);
    state.rack.as_mut().expect("accepted Rack stretch").expansion = Some(Expansion { avatar, site_entry, life });
    resume::<TRACE, R>(state, registry, trace);
    Ok(())
}
