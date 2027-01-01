use crate::engine::DamageOrigin;
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::ecs::geometry;
use crate::ecs::relocate::{Relocation, plan_unit_relocation};
use crate::ecs::world::Location;
use crate::effects::{EffectCtx, EffectOp, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply};
use crate::grid::{Loc, Region, adjacent_mask, bit, nearby_mask};
use crate::movement::{
    CrossingWalls, Displacement, ForcedMoves, MovementRule, nearby_protection, protected_from_forced_move,
};
use crate::movement::spell::{AfterFire, AfterFireTail};
use crate::slots::Slots;
use crate::state::{GameState, PerUnit, Phase, PlayerId, Unit};
use crate::unit_magic::FinalZone;

pub(crate) fn can_move_below(state: &GameState, actor: PlayerId, unit: &Unit, region: Region) -> bool {
    !unit.is_avatar
        && !unit.marked_for_death
        && unit.cage().is_none()
        && unit.region == Region::Surface
        && geometry::occupied_squares(unit) & !state.terrain_masks().locations(region) == 0
        && !protected_from_forced_move(state, actor, unit)
        && (region != Region::Underwater
            || (crate::catalog::site_modifiers::blocked_water_transitions(state, unit)
                & geometry::occupied_squares(unit) == 0
                && !nearby_protection(state, unit, Displacement::Submerge)))
}

fn can_move_up(state: &GameState, actor: PlayerId, unit: &Unit) -> bool {
    let squares = geometry::occupied_squares(unit);
    let terrain = state.terrain_masks();
    !unit.is_avatar
        && !unit.marked_for_death
        && unit.cage().is_none()
        && matches!(unit.region, Region::Underwater | Region::Underground)
        && squares & !terrain.locations(Region::Surface) == 0
        && !protected_from_forced_move(state, actor, unit)
        && squares & terrain.water & crate::catalog::site_modifiers::blocked_water_transitions(state, unit) == 0
}

fn move_below(
    state: &mut GameState,
    actor: PlayerId,
    index: usize,
    region: Region,
    moves: &mut ForcedMoves,
) -> bool {
    let unit = state.units[index];
    if !can_move_below(state, actor, &unit, region) {
        return false;
    }
    let target = Location::try_from(Loc {
        sq: unit.sq,
        region,
    })
    .expect("checked depth");
    let plan = plan_unit_relocation(state, index, target, Relocation::Forced)
        .expect("validated depth relocation");
    for &movement in &plan.commit_with_moves() {
        moves.push(movement);
    }
    true
}

/// No card waits for this. Its site can still flood before the action ends.
pub(crate) fn burrow_unit(state: &mut GameState, actor: PlayerId, index: usize) {
    crate::causes::quietly(state, |state| move_below(state, actor, index, Region::Underground, &mut ForcedMoves::new()));
}

/// Entry into water may cause a second, vertical relocation. Preserve its
/// surface origin and let the arrival settlement retain the outer action.
pub(crate) fn submerge_on_entry(state: &mut GameState, actor: PlayerId, id: u16) {
    let Some(index) = state.unit_index(id) else { return };
    let mut moves = ForcedMoves::new();
    if move_below(state, actor, index, Region::Underwater, &mut moves) {
        AfterFire::entry_depth(state, moves);
    }
}

fn trace_depth<const TRACE: bool>(moves: &ForcedMoves, trace: &mut Vec<TraceHit>) {
    if TRACE {
        for &(mover, to) in moves {
            trace.push(TraceHit {
                card: mover.card,
                controller: mover.controller,
                hook_kind: HookKind::ForcedMove {
                    mover: mover.id,
                    to,
                },
            });
        }
    }
}

/// What waits for a unit to submerge reacts once the effect that moved it settles.
fn gone_below<const TRACE: bool>(state: &mut GameState, moves: ForcedMoves, trace: &mut Vec<TraceHit>) {
    trace_depth::<TRACE>(&moves, trace);
    crate::catalog::forced_travel::queue_arrivals(state, moves);
}

pub(crate) fn cast_depth<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> bool {
    use crate::generated_rule_permissions::RelocationSpell::StepToWaterThenSubmerge;
    enum Depth {
        Target(Region),
        Site(Region),
        StepToWater { diagonal: bool },
    }
    let operations = crate::generated_effects::CARD_IR[ctx.source_card.0 as usize].on_cast;
    let operation = match (ctx.source_card.relocation(), operations) {
        (Some(StepToWaterThenSubmerge { diagonal }), _) => Depth::StepToWater { diagonal },
        (_, [EffectOp::DepthTarget(region)]) => Depth::Target(*region),
        (_, [EffectOp::DepthSite(region)]) => Depth::Site(*region),
        _ => return false,
    };
    if registry.on_cast(ctx.source_card).is_some() {
        return false;
    }
    #[cfg(feature = "serde")]
    crate::ecs::snapshot::cast_route(ctx.source_card, "Native", "cast_depth");
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: ctx.controller,
            hook_kind: HookKind::Cast,
        });
    }
    state
        .kill_credit
        .record(crate::ecs::credit::Cause::Magic, ctx.source_unit, None);
    let mut moved = ForcedMoves::new();
    match operation {
        Depth::Target(region) => move_target(state, ctx, region, &mut moved),
        Depth::Site(region) => move_site(state, ctx, region, &mut moved),
        Depth::StepToWater { diagonal } => {
            call_of_the_sea::<TRACE, R>(state, ctx, diagonal, zone, registry, trace);
            return true;
        }
    }
    trace_depth::<TRACE>(&moved, trace);
    AfterFire::start::<TRACE, R>(
        moved,
        Some(AfterFireTail::Depth { spell: Some(zone) }),
        state,
        registry,
        trace,
    );
    true
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct EelChoice {
    player: PlayerId,
    eel_id: u16,
    from: Loc,
}

impl EelChoice {
    fn targets(self, state: &GameState) -> impl Iterator<Item = u16> + '_ {
        state
            .units
            .iter()
            .filter(move |unit| {
                unit.id != self.eel_id
                    && geometry::occupies(state, unit, self.from)
                    && can_move_below(state, self.player, unit, Region::Underwater)
            })
            .map(|unit| unit.id)
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum DepthChoice {
    Drag(EelChoice),
    Adtonitum(EffectCtx),
    UnburrowDesert(EffectCtx),
}

impl DepthChoice {
    pub(crate) fn ask(self, state: &mut GameState, after: AfterFire) {
        let choice = AccessPrompt::new(state, self);
        #[cfg(feature = "copy-profile")]
        crate::state::COPY_DETAIL.with_borrow_mut(|p| {
            *p.depth_suspensions.entry(after.moves.len()).or_default() += 1;
            if after.moves.spilled() {
                *p.depth_spills.entry(after.moves.len()).or_default() += 1;
            }
        });
        state.depth_response = Some(Box::new(DepthResponse {
            choice: Some(choice),
            after,
        }));
    }
}

impl AccessPayload for DepthChoice {
    fn player(self) -> PlayerId {
        match self {
            Self::Drag(choice) => choice.player,
            Self::Adtonitum(ctx) | Self::UnburrowDesert(ctx) => ctx.controller,
        }
    }

    fn actions(self, state: &GameState, player: PlayerId, mut offer: impl FnMut(Action)) {
        if player != self.player() {
            return;
        }
        match self {
            Self::Drag(choice) => {
                for unit_id in std::iter::once(None).chain(choice.targets(state).map(Some)) {
                    offer(Action::ChooseDrag { source_id: choice.eel_id, unit_id });
                }
            }
            Self::Adtonitum(ctx) => {
                let unit_id = ctx.source_unit.expect("Adtonitum source");
                for deal_damage in [false, true] {
                    offer(Action::ChooseDamage { origin: DamageOrigin::Unit(unit_id), deal: deal_damage });
                }
            }
            Self::UnburrowDesert(ctx) => {
                offer(Action::ChooseGenesisTarget { id: None, at: None });
                for sq in unburrow_desert_candidates(state, ctx.source_card, ctx.sq) {
                    offer(Action::ChooseGenesisTarget {
                        id: None,
                        at: Some(Loc {
                            sq,
                            region: Region::Surface,
                        }),
                    });
                }
            }
        }
    }
}

pub(crate) fn eel_drag(state: &GameState, before: Unit, to: Loc) -> Option<DepthChoice> {
    if before.region != Region::Surface || to.region != Region::Underwater {
        return None;
    }
    let unit = state.units[state.unit_index(before.id)?];
    if !super::has_movement_rule(state, &unit, MovementRule::DragOnSubmerge) {
        return None;
    }
    let choice = EelChoice {
        player: unit.controller,
        eel_id: unit.id,
        from: Loc {
            sq: before.sq,
            region: before.region,
        },
    };
    choice
        .targets(state)
        .next()
        .map(|_| DepthChoice::Drag(choice))
}

fn adtonitum_candidates(state: &GameState, ctx: EffectCtx) -> impl Iterator<Item = u16> + '_ {
    state
        .units
        .iter()
        .filter(move |unit| {
            Some(unit.id) != ctx.source_unit
                && !unit.marked_for_death
                && geometry::occupies(
                    state,
                    unit,
                    Loc {
                        sq: ctx.sq,
                        region: ctx.region,
                    },
                )
        })
        .map(|unit| unit.id)
}

fn stop_damage(card: crate::cards::CardId) -> Option<i16> {
    card.movement_rules().iter().find_map(|rule| match rule {
        MovementRule::DamageOtherOnStop(amount) => Some(*amount),
        _ => None,
    })
}

pub(crate) fn adtonitum_stop(state: &GameState, before: Unit, to: Loc) -> Option<DepthChoice> {
    let live = &state.units[state.unit_index(before.id)?];
    let source_card = crate::abilities_layer::active_rule(state, live, |card| stop_damage(card).map(|_| card))?;
    if (live.sq, live.region) != (to.sq, to.region)
        || (before.sq, before.region) == (to.sq, to.region)
    {
        return None;
    }
    let ctx = EffectCtx {
        source_card,
        source_unit: Some(live.id),
        controller: live.controller,
        sq: to.sq,
        region: to.region,
        target_unit: None,
        target_sq: None,
    };
    adtonitum_candidates(state, ctx)
        .next()
        .map(|_| DepthChoice::Adtonitum(ctx))
}

fn unburrow_desert_candidates(state: &GameState, card:crate::cards::CardId, sq: u8) -> impl Iterator<Item = u8> + '_ {
    let nearby = match card.on_unburrow() {
        Some(crate::generated_rule_permissions::Unburrow::MayRepeatDesertGenesis {diagonal}) => {
            if diagonal {nearby_mask(sq,state.edges_connected())} else {crate::grid::adjacent_area(sq,state.edges_connected())}
        }
        None=>0,
    };
    state.sites.iter().flatten().filter_map(move |site| {
        (nearby & bit(site.sq) != 0 && crate::ecs::site_genesis::desert_has_genesis(state, site))
            .then_some(site.sq)
    })
}

/// Whether the unit would act if it unburrowed at one of these squares.
pub(crate) fn acts_when_unburrowed(state: &GameState, unit: &Unit, squares: u32) -> bool {
    crate::abilities_layer::active_rule(state, unit, |card| card.on_unburrow().map(|_| card)).is_some_and(|card| {
        geometry::squares(squares).any(|sq| unburrow_desert_candidates(state, card, sq).next().is_some())
    })
}

pub(crate) fn unburrow_desert(
    state: &GameState,
    unit_id: u16,
    from: Loc,
    to: Loc,
) -> Option<DepthChoice> {
    if from.region != Region::Underground || to.region != Region::Surface {
        return None;
    }
    let live = &state.units[state.unit_index(unit_id)?];
    let source_card = crate::abilities_layer::active_rule(state, live, |card| card.on_unburrow().map(|_| card))?;
    if live.marked_for_death
        || (live.sq, live.region) != (to.sq, to.region)
    {
        return None;
    }
    unburrow_desert_candidates(state, source_card, to.sq).next()?;
    Some(DepthChoice::UnburrowDesert(EffectCtx {
        source_card,
        source_unit: Some(live.id),
        controller: live.controller,
        sq: to.sq,
        region: to.region,
        target_unit: None,
        target_sq: None,
    }))
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct DepthResponse {
    choice: Option<AccessPrompt<DepthChoice>>,
    after: AfterFire,
}

impl DepthResponse {
    pub(crate) fn hold_move_attack(&mut self, movement: crate::engine::MoveAttack) {
        self.after.hold_move_attack(movement);
    }

    pub(crate) fn prompt(&self) -> Option<&AccessPrompt<impl AccessPayload>> {
        self.choice.as_ref()
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let pending = state
        .depth_response
        .as_ref()
        .expect("pending depth response");
    let choice = pending
        .choice
        .as_ref()
        .expect("pending depth choice")
        .payload();
    if let (
        DepthChoice::Drag(choice),
        Action::ChooseDrag {
            unit_id: Some(id), ..
        },
    ) = (choice, action)
        && !choice.targets(state).any(|target| target == id)
    {
        return Err("illegal Unland Eel drag");
    }
    if let (
        DepthChoice::UnburrowDesert(ctx),
        Action::ChooseGenesisTarget {
            id: None,
            at: Some(at),
        },
    ) = (choice, action)
        && (at.region != Region::Surface
            || !unburrow_desert_candidates(state, ctx.source_card, ctx.sq).any(|sq| sq == at.sq))
    {
        return Err("illegal Desert Genesis choice");
    }
    let pending = state
        .depth_response
        .as_mut()
        .expect("pending depth response");
    AccessPrompt::complete(
        &mut pending.choice,
        player,
        action,
        "illegal depth response",
    )?;
    let pending = state
        .depth_response
        .take()
        .expect("accepted depth response");
    match (choice, action) {
        (DepthChoice::Drag(_), Action::ChooseDrag { unit_id, .. }) => {
            let mut moves = ForcedMoves::new();
            if let Some(index) = unit_id.and_then(|id| state.unit_index(id)) {
                move_below(state, player, index, Region::Underwater, &mut moves);
                trace_depth::<TRACE>(&moves, trace);
            }
            pending
                .after
                .resume_with_depth_moves::<TRACE, R>(moves, state, registry, trace);
        }
        (DepthChoice::Adtonitum(ctx), Action::ChooseDamage { origin: DamageOrigin::Unit(_), deal: deal_damage }) => {
            if deal_damage && let Some(amount) = stop_damage(ctx.source_card) {
                let candidates: smallvec::SmallVec<[u16; 4]> =
                    adtonitum_candidates(state, ctx).collect();
                crate::random::damage_unit::<TRACE, R>(
                    state, ctx, &candidates, amount,
                    crate::damage::scripted::Return::Movement(Box::new(pending.after)),
                    registry, trace,
                );
            } else {
                pending.after.settle_depth::<TRACE, R>(state, registry, trace);
            }
        }
        (DepthChoice::UnburrowDesert(ctx), Action::ChooseGenesisTarget { id: None, at }) => {
            if let Some(at) = at {
                crate::ecs::site_genesis::start_desert::<TRACE, R>(
                    state,
                    ctx.controller,
                    ctx.source_card,
                    at.sq,
                    pending.after,
                    registry,
                    trace,
                );
            } else {
                pending.after.settle_depth::<TRACE, R>(state, registry, trace);
            }
        }
        _ => unreachable!("accepted depth response"),
    }
    Ok(())
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(pending) = state.depth_response.take() {
        pending.after.finish_spell(state);
    }
}

pub(crate) fn card_choices(
    state: &GameState,
    caster: &crate::state::Unit,
    spell: crate::cards::CardId,
    mut offer: impl FnMut(u16),
) {
    let origin = Loc {
        sq: caster.sq,
        region: caster.region,
    };
    let regions = geometry::regions_at(state, origin);
    for unit in &state.units {
        if !unit.is_avatar
            && geometry::shares_region(state, origin, unit)
            && crate::catalog::magic::can_target_unit(state, caster, spell, unit)
        {
            offer(unit.id);
        }
    }
    for artifact in &state.artifacts {
        if geometry::regions_at(
            state,
            Loc {
                sq: artifact.sq,
                region: artifact.region,
            },
        ) & regions
            != 0
            && !artifact
                .carried_by
                .and_then(|id| state.unit_index(id))
                .is_some_and(|slot| !state.sees_past_stealth(caster.id, caster.controller, &state.units[slot]))
        {
            offer(artifact.id);
        }
    }
}

pub(crate) fn target_card<const TRACE: bool>(
    state: &mut GameState,
    ctx: &EffectCtx,
    region: Region,
    trace: &mut Vec<TraceHit>,
) {
    let mut moves = ForcedMoves::new();
    move_target(state, ctx, region, &mut moves);
    gone_below::<TRACE>(state, moves, trace);
}

fn move_target(state: &mut GameState, ctx: &EffectCtx, region: Region, moves: &mut ForcedMoves) {
    let Some(id) = ctx.target_unit else { return };
    let terrain = state.terrain_masks();
    let sites = if region == Region::Underwater {
        terrain.water
    } else {
        terrain.land
    };
    if let Some(index) = state.unit_index(id) {
        let unit = state.units[index];
        if unit.controller != ctx.controller && unit.ward && !unit.is_disabled() {
            state.units[index].ward = false;
        } else if sites & bit(unit.sq) != 0 {
            move_below(state, ctx.controller, index, region, moves);
        }
    } else if let Some(index) = state
        .artifacts
        .iter()
        .position(|artifact| artifact.id == id)
    {
        let artifact = state.artifacts[index];
        if artifact.region != Region::Surface || sites & bit(artifact.sq) == 0 {
            return;
        }
        let brought_bearer = artifact
            .carried_by
            .and_then(|id| state.unit_index(id))
            .is_some_and(|bearer| move_below(state, ctx.controller, bearer, region, moves));
        if !brought_bearer {
            change_artifact_depth(state, index, region, moves);
        }
    }
}

/// Resolve all of a spell's downward drags on the same pre-move terrain.
/// Selecting carried gear brings its bearer when possible, as with Bury.
pub(crate) fn drag_below<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    actor: PlayerId,
    targets: &[u16],
    check_ward: bool,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if targets.is_empty() { return; }
    let region = Region::Underground;
    let mut selected = Slots::default();
    for &id in targets {
        if let Some(index) = state.unit_index(id) {
            let unit = &mut state.units[index];
            if !check_ward || unit.controller == actor || !crate::effects::consume_ward(unit) {
                selected.insert(index);
            }
        } else if let Some(index) = state.artifacts.iter().find(|a| a.id == id)
            .and_then(|a| a.carried_by).and_then(|bearer| state.unit_index(bearer))
        {
            selected.insert(index);
        }
    }
    let mut moves = change_depth(state, region, &Slots::default(), |s, index, unit| {
        selected.contains(index) && can_move_below(s, actor, unit, region)
    });
    for index in 0..state.artifacts.len() {
        let item = state.artifacts[index];
        if item.region == Region::Surface && targets.contains(&item.id) {
            change_artifact_depth(state, index, region, &mut moves);
        }
    }
    trace_depth::<TRACE>(&moves, trace);
    AfterFire::start::<TRACE, R>(moves, None, state, registry, trace);
}

pub(crate) fn target_site<const TRACE: bool>(
    state: &mut GameState,
    ctx: &EffectCtx,
    region: Region,
    trace: &mut Vec<TraceHit>,
) {
    let mut moves = ForcedMoves::new();
    move_site(state, ctx, region, &mut moves);
    gone_below::<TRACE>(state, moves, trace);
}

fn move_site(state: &mut GameState, ctx: &EffectCtx, region: Region, moves: &mut ForcedMoves) {
    let Some(sq) = ctx.target_sq else { return };
    let terrain = state.terrain_masks();
    let sites = if region == Region::Underwater {
        terrain.water
    } else {
        terrain.land
    };
    move_occupants(state, ctx.controller, sites & bit(sq), region, &protected_units(state), moves);
}

/// Area magic and auras act on the minions and artifacts separately.
/// Hummocks protects a minion even when its carried gear must go below.
pub(crate) fn occupants<const TRACE: bool>(
    state: &mut GameState,
    actor: PlayerId,
    sites: u32,
    region: Region,
    mut spared: Slots,
    trace: &mut Vec<TraceHit>,
) {
    let mut moves = ForcedMoves::new();
    spared.extend(protected_units(state).iter());
    move_occupants(state, actor, sites, region, &spared, &mut moves);
    gone_below::<TRACE>(state, moves, trace);
}

/// A unit's ability bypasses protection from non-unit cards.
pub(crate) fn submerge_from_unit<const TRACE: bool>(
    state: &mut GameState,
    actor: PlayerId,
    sites: u32,
    trace: &mut Vec<TraceHit>,
) {
    let mut moves = ForcedMoves::new();
    move_occupants(state, actor, sites, Region::Underwater, &Slots::default(), &mut moves);
    gone_below::<TRACE>(state, moves, trace);
}

/// A site can submerge minions including their cargo, but a protected
/// passenger may neither be selected directly nor follow a carrier.
pub(crate) fn submerge_selected<const TRACE: bool>(
    state: &mut GameState,
    actor: PlayerId,
    affected: &Slots,
    trace: &mut Vec<TraceHit>,
) {
    let spared = Slots::of(&state.units, |_| true).iter().filter(|&slot| !affected.contains(slot)).collect();
    let moves = change_depth(state, Region::Underwater, &spared, |s, _, unit| {
        can_move_below(s, actor, unit, Region::Underwater)
    });
    gone_below::<TRACE>(state, moves, trace);
}

fn change_artifact_depth(state: &mut GameState, index: usize, region: Region, moves: &mut ForcedMoves) {
    let artifact = state.artifacts[index];
    state.artifacts[index].region = region;
    state.artifacts[index].carried_by = None;
    let dest = Loc { sq: artifact.sq, region };
    crate::ecs::relocate::relocate_cage_prisoners(state, &artifact, dest, moves);
}

fn move_occupants(
    state: &mut GameState,
    actor: PlayerId,
    sites: u32,
    region: Region,
    spared: &Slots,
    moves: &mut ForcedMoves,
) {
    units_below(state, actor, sites, region, spared, moves);
    for index in 0..state.artifacts.len() {
        let artifact = state.artifacts[index];
        if artifact.region == Region::Surface && sites & bit(artifact.sq) != 0 {
            change_artifact_depth(state, index, region, moves);
        }
    }
}

fn units_below(
    state: &mut GameState,
    actor: PlayerId,
    sites: u32,
    region: Region,
    spared: &Slots,
    moves: &mut ForcedMoves,
) {
    moves.extend(change_depth(state, region, spared, |state, _, unit| {
        sites & geometry::occupied_squares(unit) != 0
            && can_move_below(state, actor, unit, region)
    }));
}

// Check all occupants against the same terrain and move each carrier
// with its cargo. Tide Naiads keep the site flooded until all are under.
fn change_depth(
    state: &mut GameState,
    region: Region,
    spared: &Slots,
    selected: impl Fn(&GameState, usize, &Unit) -> bool,
) -> ForcedMoves {
    let destinations = state.units.iter().enumerate().map(|(index, unit)| {
        (!spared.contains(index) && selected(state, index, unit)).then_some(Loc { sq: unit.sq, region })
    }).collect::<PerUnit<_>>();
    plan_all_but(state, &destinations, spared).expect("validated depth relocation").commit()
}

fn plan_all_but<'a>(
    state: &'a mut GameState, destinations: &[Option<Loc>], spared: &Slots,
) -> Result<crate::ecs::relocate::DisplacementPlan<'a>, crate::ecs::relocate::MoveFault> {
    let eligible = (0..state.units.len()).filter(|&slot| !spared.contains(slot)).collect();
    crate::ecs::relocate::plan_unit_displacements(state, destinations, &eligible)
}

/// Who rises from below, and what to resume after unburrow triggers.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Raise {
    Site,
    Engine { unit: u16 },
    Spell {
        zone: FinalZone,
        token: crate::cards::CardId,
        count: u8,
    },
}

impl Raise {
    pub(crate) fn at<const TRACE: bool, R: ScriptRegistry>(
        self, state: &mut GameState, actor: PlayerId, from: Loc, registry: &R, trace: &mut Vec<TraceHit>,
    ) {
        let mut moves = change_depth(state, Region::Surface, &Slots::default(), |state, _, unit| {
            geometry::occupies(state, unit, from)
                && can_move_up(state, actor, unit)
                && match self {
                    Self::Site => !state.unit_ignores_site_abilities(unit),
                    Self::Engine { unit: id } => unit.id == id,
                    Self::Spell { .. } => true,
                }
        });
        if matches!(self, Self::Spell { .. }) {
            for i in 0..state.artifacts.len() {
                let artifact = state.artifacts[i];
                if artifact.sq == from.sq && artifact.region == from.region {
                    change_artifact_depth(state, i, Region::Surface, &mut moves);
                }
            }
        }
        trace_depth::<TRACE>(&moves, trace);
        let tail = AfterFireTail::Raise { actor, sq: from.sq, source: self };
        AfterFire::start::<TRACE, R>(moves, Some(tail), state, registry, trace);
    }
}

/// Whether `actor` could force `unit` from the surface to the underwater region where it stands.
pub(crate) fn can_sink(state: &GameState, actor: PlayerId, unit: &Unit) -> bool {
    can_move_below(state, actor, unit, Region::Underwater)
}

/// Force one unit from the surface to the underwater region. Returns whether it moved.
pub(crate) fn sink_unit<const TRACE: bool>(
    state: &mut GameState,
    actor: PlayerId,
    id: u16,
    trace: &mut Vec<TraceHit>,
) -> bool {
    let Some(index) = state.unit_index(id) else { return false };
    let mut moves = ForcedMoves::new();
    let moved = move_below(state, actor, index, Region::Underwater, &mut moves);
    gone_below::<TRACE>(state, moves, trace);
    moved
}

fn call_of_the_sea<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: &EffectCtx,
    diagonal: bool,
    zone: FinalZone,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let terrain = state.terrain_masks();
    let Some(sq) = ctx.target_sq.filter(|&sq| terrain.water & bit(sq) != 0) else {
        zone.transfer(state);
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
        return;
    };
    let target = bit(sq);
    let adjacent = if diagonal { nearby_mask(sq, terrain.wrap) & !target } else { adjacent_mask(sq, terrain.wrap) };
    WaterSteps {
        player: ctx.controller,
        source: ctx.source_card,
        zone,
        target: Loc { sq, region: Region::Surface },
        adjacent,
        origins: smallvec::SmallVec::new(),
    }.advance::<TRACE, R>(state, registry, trace);
}

/// The spell controller chooses between equally short steps before any
/// unit moves. A chosen square identifies the moving portion, even for
/// an irregular body whose anchor remains outside the destination site.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct WaterSteps {
    pub player: PlayerId,
    pub source: crate::cards::CardId,
    pub zone: FinalZone,
    pub target: Loc,
    adjacent: u32,
    /// Each unit whose starting portion was chosen, with the square of that portion.
    origins: smallvec::SmallVec<[(u16, u8); 2]>,
}

impl WaterSteps {
    pub(crate) fn choose<const TRACE: bool, R: ScriptRegistry>(
        mut self, state: &mut GameState, id: u16, from: Loc, registry: &R, trace: &mut Vec<TraceHit>,
    ) {
        self.origins.push((id, from.sq));
        self.advance::<TRACE, R>(state, registry, trace);
    }

    fn advance<const TRACE: bool, R: ScriptRegistry>(
        self, state: &mut GameState, registry: &R, trace: &mut Vec<TraceHit>,
    ) {
        let terrain = state.terrain_masks();
        let spared = protected_units(state);
        let mut steps_taken: PerUnit<Option<(u8, Loc)>> = smallvec::smallvec![None; state.units.len()];
        for (index, unit) in state.units.iter().enumerate() {
            // A body already at the destination cannot step closer.
            if spared.contains(index) || geometry::occupies(state, unit, self.target) { continue; }
            let steps = super::site_displacement::steps_to_site(
                state, unit, terrain, self.target.sq, self.adjacent, Some(self.target.region),
            );
            let mut options = steps.iter().filter(|(from, _)| {
                self.origins.iter().all(|&(id, sq)| id != unit.id || sq == from.sq)
            });
            let Some(&(from, dest)) = options.next() else { continue };
            if options.next().is_some() {
                let origins = steps.iter().fold(0, |mask, (from, _)| mask | bit(from.sq));
                let choice = crate::ecs::forms::Choice::WaterStep { id: unit.id, plan: self, origins };
                state.form_choice = Some(AccessPrompt::new(state, choice));
                return;
            }
            steps_taken[index] = Some((from.sq, dest));
        }
        // Both the physical portion and the destination are now fixed for
        // every unit. Preserve the starting portion for cargo and crossings.
        for (unit, step) in state.units.iter_mut().zip(&steps_taken) {
            if let &Some((sq, _)) = step && geometry::expands(unit) {
                geometry::anchor_on(unit, Loc { sq, region: self.target.region });
            }
        }
        let walls = CrossingWalls::capture(state, terrain.wrap);
        let destinations = steps_taken.iter().map(|step| step.map(|(_, dest)| dest)).collect::<PerUnit<_>>();
        let moves = plan_all_but(state, &destinations, &spared)
            .expect("validated steps toward water").commit();
        let tail = Some(AfterFireTail::CallOfTheSea {
            actor: self.player, square: self.target.sq, zone: self.zone,
        });
        let crossings = walls.batch(&moves);
        if crossings.is_empty() {
            AfterFire::batch::<TRACE, R>(moves, tail, state, registry, trace);
        } else {
            AfterFire::crossed::<TRACE, R>(moves, tail, crossings, true, state, registry, trace);
        }
    }
}

// Each instruction checks protection afresh. A minion can gain protection
// by taking the first step or by surviving a site arrival trigger.
fn protected_units(state: &GameState) -> Slots {
    Slots::of(&state.units, |unit| state.unit_protected_from_non_unit(unit))
}

pub(crate) fn submerge_after_call<const TRACE: bool>(
    state: &mut GameState,
    actor: PlayerId,
    square: u8,
    trace: &mut Vec<TraceHit>,
) -> ForcedMoves {
    let mut moves = ForcedMoves::new();
    let target = bit(square);
    if state.phase != Phase::Over && state.terrain_masks().water & target != 0 {
        let spared = protected_units(state);
        units_below(state, actor, target, Region::Underwater, &spared, &mut moves);
        trace_depth::<TRACE>(&moves, trace);
    }
    moves
}
