//! Catalog implementations for Artifacts and Avatars.

use crate::actions::locations_within_two_steps;
use crate::artifact_activation::{Relic, WeaponDamage, helpers, tap_crew};
use crate::cards::{CardDef, CardId, Elements, Keywords};
use crate::ecs::geometry;
use crate::ecs::lifecycle::{ArtifactDestination, ArtifactOrder, dispel_aura, remove_artifact_at};
use crate::effects::{EffectCtx, TraceHit};
use crate::engine::{Action, draw_spellbook, Activation};
use crate::generated_cards::UNDEAD_MINION_TYPE;
use crate::generated_rule_permissions::{WeaponCost, WeaponTarget};
use crate::grid::{GRID_W, Loc, Region, adjacent_area, bit, nearby_mask};
use crate::state::{Artifact, GameState, PlayerId, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct MixBuff {
    pub unit_id: u16,
    pub elements_mask: u8,
    pub discount: u16,
    pub one_shot: bool,
    pub grant_spellcaster: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryBlockFilter {
    Evil,
    Airborne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PermanentStaticRule {
    UndeadRowPrivileges,
    BlockEnemyGroundMovement,
    DisableFaeriesHere,
    BlockEntry { filter: EntryBlockFilter },
    RaiseNearbyDamageTo { minimum: i16 },
    DiscountFirstKnight { discount: u16 },
}

pub(crate) fn movement_bonus(state: &GameState, unit: &Unit) -> u8 {
    let mut bonus = 0u8;
    for artifact in state.active_bearer_artifacts(unit) {
        // Minion-only grants require carried equipment, excluding the unit's own animated form.
        if !unit.is_avatar && artifact.carried_by == Some(unit.id) {
            bonus = bonus.saturating_add(crate::generated_cards::bearer_steps(artifact.card));
        }
        if let Some(crate::sites::rules::ArtifactAbility::BearerMovementBonus { bonus: delta }) =
            artifact.card.artifact_ability()
            && delta > 0
        {
            bonus = bonus.saturating_add(delta as u8);
        }
    }
    bonus
}

pub(crate) fn permits_spell(caster: CardId, spell: &CardDef) -> bool {
    match caster.artifact_ability() {
        Some(crate::sites::rules::ArtifactAbility::NonFireSpellcaster) => {
            spell.elements.0 & Elements::FIRE == 0 && spell.thresholds.fire == 0
        }
        _ => true,
    }
}

pub(crate) fn has_cold_iron_rod(state: &GameState) -> bool {
    state
        .artifacts
        .iter()
        .any(|artifact| artifact.card.permanent_static_rule() == Some(PermanentStaticRule::DisableFaeriesHere))
}

pub(crate) fn artifact_disables_unit(state: &GameState, unit: &Unit) -> bool {
    if unit.is_avatar {
        return false;
    }
    if state.belongs_to(unit, crate::generated_cards::FAERIE_MINION_TYPE) {
        let has_rod = state.artifacts.iter().any(|rod| {
            rod.card.permanent_static_rule() == Some(PermanentStaticRule::DisableFaeriesHere)
                && !state.artifact_silenced_by_acid_rain(rod)
                && geometry::locations(state, unit)
                    .any(|at| at.sq == rod.sq && at.region == rod.region)
        });
        if has_rod {
            return true;
        }
    }
    false
}

pub(crate) fn cannot_be_disabled(unit: &Unit) -> bool {
    (unit.card.artifact_ability() == Some(crate::sites::rules::ArtifactAbility::ImmuneToDisableAndForcedMove)
        && !unit.silenced)
        || crate::catalog::minion_genesis::cannot_be_disabled(unit)
        || unit.extra_keywords.has(crate::cards::Keywords::CANNOT_BE_DISABLED)
}

pub(crate) fn protected_from_forced_move(unit: &Unit) -> bool {
    unit.card.artifact_ability() == Some(crate::sites::rules::ArtifactAbility::ImmuneToDisableAndForcedMove)
        && !unit.silenced
}

fn entry_blockers(
    state: &GameState,
    airborne: bool,
    evil: impl Fn() -> bool,
) -> impl Iterator<Item = &Artifact> {
    state.artifacts.iter().filter(move |artifact| {
        match artifact.card.permanent_static_rule() {
            Some(PermanentStaticRule::BlockEntry { filter: EntryBlockFilter::Airborne }) => {
                airborne && !state.artifact_silenced_by_acid_rain(artifact)
            }
            Some(PermanentStaticRule::BlockEntry { filter: EntryBlockFilter::Evil }) => {
                evil() && !state.artifact_silenced_by_acid_rain(artifact)
            }
            _ => false,
        }
    })
}

/// `summoner` matters because Corruptor adds types to its player's cards everywhere.
pub(crate) fn artifact_summon_bans(state: &GameState, summoner: PlayerId, card: CardId, region: Region) -> u32 {
    let airborne = card.def().keywords.has(Keywords::AIRBORNE);
    entry_blockers(state, airborne, || state.evil_in_hand(summoner, card))
        .filter(|artifact| artifact.region == region)
        .fold(0, |mask, artifact| mask | bit(artifact.sq))
}

/// Bans on entering locations and on ground movement specifically.
pub(crate) fn movement_bans(state: &GameState, unit: &Unit, keywords: Keywords) -> ([u32; 4], u32) {
    let mut locations = [0; 4];
    let mut ground = 0;
    if state.artifacts.is_empty() { return (locations, ground); }
    // This limits a move made now, so it uses the player who controls the unit now.
    let controller = unit.controller;

    // Bailey: Enemies can't move to here on the ground.
    if !keywords.has(Keywords::AIRBORNE) {
        for bailey in state.artifacts.iter().filter(|a| {
            a.card.permanent_static_rule() == Some(PermanentStaticRule::BlockEnemyGroundMovement)
                && !state.artifact_silenced_by_acid_rain(a)
        }) {
            if bailey.region == Region::Surface
                && state.artifact_controller(bailey) != Some(controller)
            {
                ground |= bit(bailey.sq);
            }
        }
    }

    if !unit.is_avatar {
        for blocker in entry_blockers(state, keywords.has(Keywords::AIRBORNE), || {
            state.treats_as_evil(unit, controller)
        }) {
            locations[blocker.region as usize] |= bit(blocker.sq);
        }
    }
    (locations, ground)
}

pub(crate) fn undead_in_arcade_row(state: &GameState, unit: &Unit) -> bool {
    state.artifacts.iter().any(|arcade| {
        arcade.card.permanent_static_rule() == Some(PermanentStaticRule::UndeadRowPrivileges)
            && !state.artifact_silenced_by_acid_rain(arcade)
            && {
                let row = arcade.sq / GRID_W as u8;
                geometry::locations(state, unit).any(|at| at.sq / GRID_W as u8 == row)
            }
    }) && state.belongs_to(unit, UNDEAD_MINION_TYPE)
}

/// Whether some step of this unit could be free.
pub(crate) fn may_step_freely(state: &GameState, unit: &Unit) -> bool {
    crate::catalog::minion_restrictions::has_free_steps(state, unit) || state.artifacts.iter().any(|a| {
        a.card.permanent_static_rule() == Some(PermanentStaticRule::UndeadRowPrivileges)
            && !state.artifact_silenced_by_acid_rain(a)
    }) && state.belongs_to(unit, UNDEAD_MINION_TYPE)
}

pub(crate) fn step_is_free(state: &GameState, unit: &Unit, from: Loc, to: Loc) -> bool {
    if crate::catalog::site_triggers::updraft_ridge_step_is_free(state, unit, from, to)
        || crate::catalog::minion_restrictions::own_step_is_free(state, unit, from, to)
    {
        return true;
    }
    let row = from.sq / GRID_W as u8;
    row == to.sq / GRID_W as u8
        && state.artifacts.iter().any(|a| {
            a.card.permanent_static_rule() == Some(PermanentStaticRule::UndeadRowPrivileges)
                && !state.artifact_silenced_by_acid_rain(a)
                && a.sq / GRID_W as u8 == row
        })
        && state.belongs_to(unit, UNDEAD_MINION_TYPE)
}

pub(crate) fn templar_discount(state: &GameState, player: PlayerId, card: &CardDef) -> u16 {
    if !crate::cards::CardId(card.id).is_knight_sir_or_dame() {
        return 0;
    }
    if state.templar_discount_used_turn[usize::from(player)] == Some(state.turn) {
        return 0;
    }
    state.avatar_of(player).map_or(0, |avatar| {
        if avatar.silenced || avatar.is_disabled() {
            return 0;
        }
        crate::abilities_layer::cards(state, avatar).into_iter()
            .find_map(|card| match card.permanent_static_rule() {
                Some(PermanentStaticRule::DiscountFirstKnight { discount }) => Some(discount),
                _ => None,
            }).unwrap_or(0)
    })
}

/// Panpipes near the unit that causes the damage, strikes included.
pub(crate) fn damage_minimums<'a>(state: &'a GameState, dealer: &'a Unit) -> impl Iterator<Item = (&'a Artifact, i16)> {
    let wrap = state.edges_connected();
    state.artifacts.iter().filter_map(move |pipes| {
        let Some(PermanentStaticRule::RaiseNearbyDamageTo { minimum }) = pipes.card.permanent_static_rule() else {
            return None;
        };
        let at = Loc { sq: pipes.sq, region: pipes.region };
        (!state.artifact_silenced_by_acid_rain(pipes)
            && geometry::overlaps_area(state, dealer, at, nearby_mask(pipes.sq, wrap)))
        .then_some((pipes, minimum))
    })
}

pub(crate) fn panpipes_minimum_damage(state: &GameState, dealer: &Unit) -> Option<i16> {
    damage_minimums(state, dealer).map(|(_, minimum)| minimum).max()
}

fn doubles_strikes(card: CardId) -> bool {
    card.artifact_ability() == Some(crate::sites::rules::ArtifactAbility::DoubleUnitStrikeDamage)
}

pub(crate) fn strike_doublers<'a>(state: &'a GameState, bearer: &Unit) -> impl Iterator<Item = &'a Artifact> {
    // A doubler modifies damage even when its bearer ignores artifact abilities.
    state.borne_artifacts(bearer).filter(|artifact| doubles_strikes(artifact.card))
}

pub(crate) fn modifies_damage(card: CardId) -> bool {
    doubles_strikes(card)
        || matches!(card.permanent_static_rule(), Some(PermanentStaticRule::RaiseNearbyDamageTo { .. }))
}

/// The splash is damage by the sword (its FAQ), so it doesn't modify a bearer protected from artifacts.
pub(crate) fn splash_sources(state: &GameState, unit: &Unit) -> smallvec::SmallVec<[CardId; 2]> {
    state.borne_artifacts(unit)
        .filter(|a| a.card.artifact_ability() == Some(crate::sites::rules::ArtifactAbility::SplashPowerWeapon))
        .map(|a| a.card)
        .collect()
}

/// Flaming Sword FAQ. Each weapon deals damage once to all other enemies
/// at the struck enemy's location. A strike against an ally never splashes.
pub(crate) fn splashes(
    state: &GameState, striker: u16, struck: u16, amount: i16,
) -> Vec<crate::damage::splash::Splash> {
    use crate::damage::splash::Splash;
    let unit = |id| state.unit_index(id).map(|slot| &state.units[slot]);
    let (Some(striker), Some(struck)) = (unit(striker), unit(struck)) else { return Vec::new() };
    if amount <= 0 || striker.controller == struck.controller {
        return Vec::new();
    }
    let weapons = splash_sources(state, striker);
    if weapons.is_empty() {
        return Vec::new();
    }
    let mut recipients: smallvec::SmallVec<[u16; 4]> = state.units.iter()
        .filter(|other| other.id != struck.id && other.controller != striker.controller
            && crate::ecs::geometry::units_share_location(state, other, struck))
        .map(|other| other.id)
        .collect();
    if recipients.is_empty() {
        return Vec::new();
    }
    recipients.sort_unstable();
    weapons.into_iter().map(|weapon| Splash {
        source: striker.id, weapon, recipients: recipients.clone(), amount,
    }).collect()
}

pub(crate) fn attack_draw(state:&GameState,unit:&Unit)->Option<(CardId,usize,bool)>{
    if unit.silenced || unit.is_disabled(){return None}
    crate::abilities_layer::cards(state,unit).into_iter().find_map(|c| match c.attack_kill()? {
        crate::generated_rule_permissions::AttackKill::DrawSpells {count,optional}=>Some((c,count,optional)),
        _=>None,
    })
}
pub(crate) fn untap_on_kill(state:&GameState,unit:&Unit,enemy:bool)->bool{
    state.active_equipment(unit.id).any(|a|matches!(a.card.attack_kill(),Some(crate::generated_rule_permissions::AttackKill::UntapBearer {enemy_only}) if !enemy_only || enemy))
}
pub(crate) fn tracks_attack_kill(state: &GameState, unit: &Unit) -> bool {
    attack_draw(state,unit).is_some() || untap_on_kill(state,unit,true)
}

pub(crate) fn mix_grants_spellcaster(state: &GameState, unit: &Unit) -> bool {
    state
        .mix_buffs
        .iter()
        .any(|b| b.unit_id == unit.id && b.grant_spellcaster)
}

pub(crate) fn mix_discount(state: &GameState, caster: Option<&Unit>, card: &CardDef) -> u16 {
    let Some(unit) = caster else { return 0 };
    state
        .mix_buffs
        .iter()
        .filter(|b| b.unit_id == unit.id && b.discount > 0 && (b.elements_mask & card.elements.0 != 0))
        .map(|b| b.discount)
        .sum()
}

pub(crate) fn mix_ignores_threshold(state: &GameState, caster_id: u16, card: &CardDef) -> bool {
    state.mix_buffs.iter().any(|b| {
        b.unit_id == caster_id
            && (b.elements_mask == 0xFF || (b.elements_mask & card.elements.0 != 0))
    })
}

/// Hand scan prefilter only. Each declaration must still check the selected caster.
pub(crate) fn player_has_any_mix_threshold_bypass(state: &GameState, player: PlayerId, card: &CardDef) -> bool {
    state.mix_buffs.iter().any(|b| {
        (b.elements_mask == 0xFF || (b.elements_mask & card.elements.0 != 0))
            && state.unit_index(b.unit_id).is_some_and(|i| state.units[i].controller == player)
    })
}

pub(crate) fn consume_mix_buffs(state: &mut GameState, caster: Option<usize>, card: &CardDef) {
    let Some(idx) = caster else { return };
    let unit_id = state.units[idx].id;
    let elems = card.elements.0;
    state
        .mix_buffs
        .retain(|b| !(b.unit_id == unit_id && b.one_shot && (b.elements_mask & elems != 0)));
}

pub(crate) fn artifact_used_this_turn(state: &GameState, artifact_id: u16) -> bool {
    state.artifact_used_turn.contains(&(artifact_id, state.turn))
}

/// Walls and Monuments adjacent to a Battering Ram. `player` must be able to target one that's a minion.
fn adjacent_structures<'a>(state: &'a GameState, player: PlayerId, ram: &Artifact) -> impl Iterator<Item = u16> + 'a {
    let (ram, at) = (ram.id, Loc { sq: ram.sq, region: ram.region });
    let adjacent = adjacent_area(at.sq, state.edges_connected());
    let walls = state.auras.iter()
        .filter(move |a| a.card.wall_rule().is_some() && a.sq_mask & adjacent != 0)
        .map(|a| a.id);
    let monuments = super::zone_choices::every_artifact(state)
        .filter(move |&(id, card, to)| to.region == at.region && bit(to.sq) & adjacent != 0
            && match state.unit_index(id).map(|index| &state.units[index]) {
                Some(unit) => (card.def().is_monument || super::minion_drags::monument_form(state, unit))
                    && state.can_see_unit_from(ram, player, unit),
                None => card.def().is_monument,
            })
        .map(|(id, ..)| id);
    walls.chain(monuments)
}

// Targets depend on the artifact and its bearer, never on which helper taps.
// Enumerate targets once, preserving their order for every eligible helper.
fn helper_choices(
    source: u16,
    mut helpers: impl Iterator<Item = u16>,
    mut targets: impl Iterator<Item = u16>,
    selected: Option<Activation>,
    mut emit: impl FnMut(Action),
) {
    if let Some(choice) = selected {
        if let Activation::WithUnit { unit_id, target_id } = choice
            && helpers.any(|id| id == unit_id)
            && targets.any(|id| id == target_id)
        {
            emit(Action::activate(source, choice));
        }
        return;
    }
    let Some(first) = helpers.next() else { return };
    let mut offer = |unit_id, target_id| {
        emit(Action::activate(source, Activation::WithUnit { unit_id, target_id }));
    };
    let Some(second) = helpers.next() else {
        for target in targets {
            offer(first, target);
        }
        return;
    };
    let ids: smallvec::SmallVec<[u16; crate::state::UNIT_CAPACITY]> = targets.collect();
    for helper in [first, second].into_iter().chain(helpers) {
        for &target in &ids {
            offer(helper, target);
        }
    }
}

pub(crate) fn offer_artifact_abilities(
    state: &GameState,
    player: PlayerId,
    artifact: &Artifact,
    rule: Relic,
    selected: Option<Activation>,
    mut emit: impl FnMut(Action),
) {
    if rule == Relic::ManaOrBanish {
        if state.artifact_controller(artifact) == Some(player) {
            emit(Action::ActivateAbility {
                source_id: artifact.id,
                ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
            });
            let any_grave = (0..2u8).any(|owner| {
                !crate::catalog::site_triggers::cemetery_protected_from_opponent(state, owner, player)
                    && !state.players[usize::from(owner)].cemetery.is_empty()
            });
            if any_grave {
                emit(Action::ActivateAbility {
                    source_id: artifact.id,
                    ability: Activation::Printed { slot: 1, target_sq: None, target_unit: None },
                });
            }
        }
        return;
    }

    if rule == Relic::DestroyStructure {
        let here = Loc { sq: artifact.sq, region: artifact.region };
        let helpers = state.units.iter().filter(|u| {
            u.controller == player && state.can_pay_tap_cost(u) && geometry::occupies(state, u, here)
        }).map(|u| u.id);
        helper_choices(artifact.id, helpers, adjacent_structures(state, player, artifact), selected, emit);
        return;
    }

    let Some(bearer_id) = artifact.carried_by else {
        return;
    };
    let Some(bearer) = state.unit_index(bearer_id).map(|i| &state.units[i]) else {
        return;
    };
    // An item can have a different controller from its bearer. The Mixes,
    // Wiccan Tools and crewed weapons have their own activation costs.
    let crewed = matches!(rule, Relic::Weapon(w) if w.cost == WeaponCost::TapBearerAndAlly);
    if crewed || matches!(rule, Relic::Discount { .. } | Relic::GrantSpellcaster) {
        if state.artifact_controller(artifact) != Some(player) {
            return;
        }
    } else if bearer.controller != player || bearer.is_disabled() {
        return;
    }

    match rule {
        Relic::Weapon(weapon) => {
            let here = Loc { sq: artifact.sq, region: artifact.region };
            let area = match weapon.target {
                WeaponTarget::AdjacentMinion => adjacent_area(here.sq, state.edges_connected()),
                WeaponTarget::UnitWithinTwoSteps => locations_within_two_steps(state, here),
            };
            let targets = state.units.iter().filter(|target| {
                !(weapon.target == WeaponTarget::AdjacentMinion && target.is_avatar)
                    && geometry::overlaps_area(state, target, here, area)
                    && state.can_see_unit_from(bearer.id, player, target)
                    && !target.protected_from_card(state, artifact.card)
            }).map(|target| target.id);
            match weapon.cost {
                WeaponCost::OnceOnYourTurn => {
                    if state.active_player == player && !artifact_used_this_turn(state, artifact.id) {
                        for target_id in targets {
                            emit(Action::activate(artifact.id, Activation::Printed {
                                slot: 0, target_sq: None, target_unit: Some(target_id),
                            }));
                        }
                    }
                }
                WeaponCost::TapBearerAndAlly => {
                    if state.can_pay_tap_cost(bearer) {
                        let helpers = helpers(state, player, bearer_id, here);
                        helper_choices(artifact.id, helpers, targets, selected, emit);
                    }
                }
            }
        }
        Relic::DrawAndTakeDamage => {
            if state.can_pay_tap_cost(bearer) {
                emit(Action::ActivateAbility {
                    source_id: artifact.id,
                    ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
                });
            }
        }
        Relic::Discount { .. } | Relic::GrantSpellcaster => {
            emit(Action::ActivateAbility {
                source_id: artifact.id,
                ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
            });
        }
        _ => {}
    }
}

pub(crate) fn activate_artifact_ability<const TRACE: bool>(
    state: &mut GameState,
    player: PlayerId,
    slot: usize,
    rule: Relic,
    action: Action,
    trace: &mut Vec<TraceHit>,
) -> Result<Option<WeaponDamage>, &'static str> {
    let Action::ActivateAbility { ability, .. } = action else { return Err("missing activation") };
    let artifact = state.artifacts[slot];
    match rule {
        Relic::ManaOrBanish => {
            if matches!(ability, Activation::Printed { slot: 1, .. }) {
                crate::catalog::site_triggers::start_ferryman_banish(state, player, slot)?;
            } else {
                remove_artifact_at(
                    state,
                    slot,
                    ArtifactDestination::Banished,
                    ArtifactOrder::KeepOrder,
                )
                .map_err(|_| "failed to banish Ferryman's Coin")?;
                state.gain_mana(player, 1);
            }
        }
        Relic::DestroyStructure => {
            let Activation::WithUnit { unit_id, target_id } = ability else { return Err("missing structure") };
            let ui = state.unit_index(unit_id).ok_or("missing unit")?;
            state.units[ui].tapped = true;
            state.units[ui].begin_interaction();
            if let Some(index) = state.unit_index(target_id)
                && crate::effects::unit_ward_blocks(&mut state.units[index], player)
            {
                return Ok(None);
            }
            if let Some(index) = state.auras.iter().position(|a| a.id == target_id) {
                dispel_aura(state, index).map_err(|_| "unable to remove wall")?;
            } else if state.unit_index(target_id).is_some() {
                crate::effects::kill_unit_id(state, target_id);
            } else {
                let index = state.artifacts.iter().position(|a| a.id == target_id)
                    .ok_or("missing monument")?;
                remove_artifact_at(state, index, ArtifactDestination::Cemetery, ArtifactOrder::KeepOrder)
                    .map_err(|_| "unable to remove monument")?;
            }
        }
        Relic::Weapon(weapon) => {
            let bearer_id = artifact.carried_by.ok_or("missing bearer")?;
            let (target_id, source_card, source_unit) = match (weapon.cost, ability) {
                (WeaponCost::OnceOnYourTurn, Activation::Printed { target_unit: Some(id), .. }) => {
                    state.artifact_used_turn.push((artifact.id, state.turn));
                    // Bull Whip lets its bearer deal damage directly.
                    let i = state.unit_index(bearer_id).ok_or("missing bearer")?;
                    state.units[i].begin_interaction();
                    (id, state.units[i].card, Some(bearer_id))
                }
                (WeaponCost::TapBearerAndAlly, Activation::WithUnit { unit_id, target_id }) => {
                    tap_crew(state, bearer_id, unit_id)?;
                    (target_id, artifact.card, None)
                }
                _ => return Err("invalid weapon cost"),
            };
            let i = state.unit_index(target_id).ok_or("missing target")?;
            if crate::effects::unit_ward_blocks(&mut state.units[i], player) {
                return Ok(None);
            }
            let ctx = EffectCtx {
                source_card,
                source_unit,
                controller: player,
                sq: artifact.sq,
                region: artifact.region,
                target_unit: Some(target_id),
                target_sq: None,
            };
            return Ok(Some(WeaponDamage { ctx, hits: vec![(target_id, weapon.damage)] }));
        }
        Relic::DrawAndTakeDamage => {
            let bearer_id = artifact.carried_by.ok_or("missing bearer")?;
            let bi = state.unit_index(bearer_id).ok_or("missing bearer")?;
            state.units[bi].tapped = true;
            state.units[bi].begin_interaction();
            crate::resolution::draw::reveal_for_damage::<TRACE>(
                state, artifact.card, player, bearer_id, 1, None, trace,
            );
        }
        Relic::Discount { .. } | Relic::GrantSpellcaster => {
            let bearer_id = artifact.carried_by.ok_or("missing bearer")?;
            crate::artifact_activation::sacrifice(state, slot)?;
            let buff = match rule {
                Relic::Discount { elements, amount } => MixBuff {
                    unit_id: bearer_id,
                    elements_mask: elements,
                    discount: amount,
                    one_shot: true,
                    grant_spellcaster: false,
                },
                Relic::GrantSpellcaster => {
                    draw_spellbook(state, player, 1);
                    MixBuff {
                        unit_id: bearer_id,
                        elements_mask: 0xFF,
                        discount: 0,
                        one_shot: false,
                        grant_spellcaster: true,
                    }
                }
                _ => unreachable!(),
            };
            state.mix_buffs.push(buff);
        }
    }
    Ok(None)
}

#[test]
fn every_printed_monument_is_a_targetable_artifact() {
    for card in crate::generated_cards::CARDS.iter().filter(|card| card.is_monument) {
        assert_eq!(card.card_type, crate::cards::CardType::Artifact, "{}", card.name);
    }
}
