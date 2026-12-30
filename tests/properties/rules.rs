//! What must be true of every game. No rule depends on which cards are in it.
use crate::table::{Scenario, Verdict, act, names_a_slot, offers, reordered, same, seen_by, settle, view};
use sorcery_engine::cards::{CardType, Keywords, card_by_name};
use sorcery_engine::ecs::geometry::{locations, occupies};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, strike_unit};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameState, Phase};
use std::collections::HashSet;

/// A minion without abilities, for rules that act on one.
const PLAIN: &str = "Bosk Troll";

pub fn offered_actions_can_be_played(game: &Scenario) -> Verdict {
    game.play(|state| {
        let actions = game.sample(offers(state, state.action_player()));
        actions.into_iter().try_for_each(|action| act(&mut state.clone(), action))
    })
}

pub fn somebody_can_always_act(game: &Scenario) -> Verdict {
    game.play(|state| {
        let stuck = offers(state, state.action_player()).is_empty();
        if stuck { Err("nobody can act".into()) } else { Ok(()) }
    })
}

/// A client lists these after every action.
pub fn a_player_never_has_too_many_choices(game: &Scenario) -> Verdict {
    game.play(|state| {
        let count = offers(state, state.action_player()).len();
        if count > 20_000 { Err(format!("{count} actions are offered")) } else { Ok(()) }
    })
}

pub fn settling_a_settled_board_changes_nothing(game: &Scenario) -> Verdict {
    game.play(|state| {
        if state.has_pending_response() { return Ok(()); }
        let mut again = state.clone();
        settle(&mut again);
        same("settling again changes the board", &view(state), &view(&again))
    })
}

pub fn replaying_an_action_gives_the_same_game(game: &Scenario) -> Verdict {
    game.play(|state| {
        let actions = game.sample(offers(state, state.action_player()));
        actions.into_iter().take(4).try_for_each(|action| {
            let [first, second] = [(); 2].map(|()| {
                let mut state = state.clone();
                let result = act(&mut state, action);
                format!("{result:?} {state:?}")
            });
            if first == second { Ok(()) } else { Err(format!("{action:?} gives two results")) }
        })
    })
}

pub fn objects_have_their_own_ids_and_stay_with_their_carrier(game: &Scenario) -> Verdict {
    game.play(|state| {
        let mut ids = HashSet::new();
        let units = state.units.iter().map(|u| (u.id, u.carried_by, None));
        let artifacts = state.artifacts.iter().map(|a| (a.id, a.carried_by, Some(Loc { sq: a.sq, region: a.region })));
        for (id, carrier, artifact) in units.chain(artifacts) {
            if !ids.insert(id) { return Err(format!("two objects have ID {id}")); }
            let Some(carrier) = carrier else { continue };
            let Some(slot) = state.unit_index(carrier) else { return Err(format!("{id} has lost its carrier")) };
            let unit = &state.units[slot];
            // Megamoeba can straddle depths. Matching the anchor alone misses
            // legal equipment, and checking just square masks misses wrong depths.
            let attached = match artifact {
                Some(at) => occupies(state, unit, at),
                None => locations(state, &state.units[state.unit_index(id).unwrap()])
                    .any(|at| occupies(state, unit, at)),
            };
            if !attached {
                return Err(format!("{id} is away from its carrier {}", unit.card.def().name));
            }
        }
        Ok(())
    })
}

pub fn avatars_never_enter_void_and_void_has_no_site(game: &Scenario) -> Verdict {
    game.play(|state| {
        for unit in &state.units {
            if !unit.is_alive() { continue; }
            if unit.is_avatar && unit.region == Region::Void {
                return Err(format!("avatar {} is in the Void at {}", unit.card.def().name, unit.sq));
            }
            if unit.region == Region::Void && state.sites[usize::from(unit.sq)].is_some() {
                return Err(format!("{} is in the Void on a site at {}", unit.card.def().name, unit.sq));
            }
        }
        Ok(())
    })
}

/// Codex, Avatar Characteristics. The two physical Avatars must survive
/// movement, zone changes, control effects and changes to the ability layer.
pub fn avatars_keep_their_identity_and_immunities(game: &Scenario) -> Verdict {
    game.play(|state| {
        if state.units.iter().filter(|unit| unit.is_avatar).count() != 2 {
            return Err("expected exactly two Avatars".into());
        }
        for player in 0..2 {
            let avatar = state.avatar_of(player).ok_or_else(|| format!("player {player} lost their Avatar"))?;
            if !avatar.is_avatar || avatar.is_disabled() || avatar.silenced || avatar.region != Region::Surface {
                return Err(format!("player {player} Avatar {} at {} {:?}, disabled {}, silenced {}",
                    avatar.card.def().name, avatar.sq, avatar.region, avatar.is_disabled(), avatar.silenced));
            }
        }
        Ok(())
    })
}

/// Codex, Life and Death's Door. Orpheus' Crossing can put a living
/// Avatar at the door, so only the implication from zero life is universal.
pub fn avatar_life_stays_within_the_current_maximum(game: &Scenario) -> Verdict {
    game.play(|state| {
        for avatar in state.units.iter().filter(|u| u.is_avatar) {
            if !(0..=avatar.max_life()).contains(&avatar.life) || (avatar.life == 0 && !avatar.deaths_door) {
                return Err(format!("{} has {}/{} life, Death's Door = {}",
                    avatar.card.def().name, avatar.life, avatar.max_life(), avatar.deaths_door));
            }
        }
        Ok(())
    })
}

/// Codex, Basic Ability, Disabled, Charge and Summoning Sickness.
/// Check the actor of each offered main action independently of its card handler.
pub fn basic_actions_respect_control_disability_and_tap_costs(game: &Scenario) -> Verdict {
    game.play(|state| {
        if state.phase != Phase::Main || state.has_pending_response() { return Ok(()); }
        for action in offers(state, state.action_player()) {
            let (id, pays_tap) = match action {
                Action::MoveUnit { unit_id, .. } | Action::MoveByPath { unit_id, .. }
                | Action::ShootRanged { unit_id, .. } => (unit_id, true),
                Action::AttackSite { attacker_id, .. } | Action::MoveAndAttack { attacker_id, .. }
                | Action::AttackUnit { attacker_id, .. } | Action::AttackUnitAt { attacker_id, .. } => (attacker_id, true),
                Action::PickUp { unit_id, .. } | Action::PickUpCargo { unit_id, .. }
                | Action::PickUpArtifacts { unit_id, .. } | Action::Drop { unit_id, .. }
                | Action::DropCargo { unit_id, .. } | Action::DropArtifacts { unit_id, .. } => (unit_id, false),
                _ => continue,
            };
            let slot = state.unit_index(id).ok_or_else(|| format!("missing actor for {action:?}"))?;
            let actor = &state.units[slot];
            if actor.controller != state.active_player || actor.is_disabled() {
                return Err(format!("{} cannot act: {action:?}", actor.card.def().name));
            }
            if pays_tap && (actor.tapped || (!actor.is_avatar && actor.entered_turn == state.turn
                && !state.unit_keywords(actor).has(Keywords::CHARGE))) {
                return Err(format!("{} cannot tap to pay for {action:?}", actor.card.def().name));
            }
        }
        Ok(())
    })
}

/// Codex, Stealth and Ward. Check settled games after any legal action, including
/// changes in control, equipment, terrain and ongoing effects.
pub fn disabled_minions_and_avatars_cannot_keep_forbidden_marks(game: &Scenario) -> Verdict {
    game.play(|state| {
        if state.has_pending_response() { return Ok(()); }
        for unit in &state.units {
            if unit.is_avatar && unit.stealth {
                return Err(format!("Avatar {} has Stealth", unit.card.def().name));
            }
            if !unit.is_avatar && unit.is_disabled() && (unit.ward || unit.stealth) {
                return Err(format!("disabled {} retains Ward or Stealth", unit.card.def().name));
            }
        }
        Ok(())
    })
}

pub fn submerged_units_stay_on_water_sites(game: &Scenario) -> Verdict {
    game.play(|state| {
        let water = state.terrain_masks().water;
        for unit in &state.units {
            if !unit.is_alive() { continue; }
            for at in locations(state, unit).filter(|at| at.region == Region::Underwater) {
                if water & (1 << at.sq) == 0 {
                    return Err(format!("submerged {} occupies non-water square {}", unit.card.def().name, at.sq));
                }
            }
        }
        Ok(())
    })
}

/// Units and artifacts are kept in arrays. Their order there means nothing.
pub fn storage_order_changes_nothing(game: &Scenario) -> Verdict {
    let start = game.build();
    let (mut state, mut other) = (start.clone(), reordered(&start, game.order));
    settle(&mut state);
    settle(&mut other);
    let mut actions_played = Vec::new();
    for choice in game.choices.iter().map(Some).chain([None]) {
        // Randomness may pick by slot, so a random effect ends the comparison.
        if state.seed != start.seed || other.seed != start.seed { return Ok(()); }
        same("another storage order gives another game", &view(&state), &view(&other))
            .map_err(|error| format!("{error}\n    after {actions_played:?}"))?;
        let Some(&choice) = choice.filter(|_| state.phase != Phase::Over) else { break };
        let actions: Vec<_> = offers(&state, state.action_player()).into_iter().filter(|action| !names_a_slot(action)).collect();
        if actions.is_empty() { break; }
        let action = actions[usize::from(choice) % actions.len()];
        actions_played.push(action);
        if act(&mut state, action).is_err() || act(&mut other, action).is_err() { break; }
    }
    Ok(())
}

pub fn swapping_the_players_mirrors_the_game(game: &Scenario) -> Verdict {
    let mut mine = game.build();
    let mut theirs = game.mirrored(&mine);
    let seeds = (mine.seed, theirs.seed);
    settle(&mut mine);
    settle(&mut theirs);
    if (mine.seed, theirs.seed) != seeds { return Ok(()); }
    same("the other player gets another game", &seen_by(&mine, 0), &seen_by(&theirs, 1))
}

/// A minion can strike in an attack or through an effect. What the strike does
/// must not depend on which.
pub fn every_way_of_striking_does_the_same(game: &Scenario) -> Verdict {
    let is_minion = |piece: &crate::table::Piece| piece.card.def().card_type == CardType::Minion;
    let mut game = game.clone();
    game.hands = [vec![], vec![]];
    game.pieces.iter_mut().for_each(|piece| piece.dying = false);
    let Some(striker) = game.pieces.iter_mut().find(|piece| is_minion(piece)) else { return Ok(()) };
    striker.tapped = false;
    let (player, sq) = (striker.owner, striker.sq);
    game.active = player;
    let mut state = game.build();
    // Leave room to heal.
    for avatar in state.units.as_mut_slice().iter_mut().filter(|unit| unit.is_avatar) { avatar.life = 10; }
    // A target that survives any strike and does no damage back.
    let Some(target) = summon_token_at(&mut state, PLAIN, 1 - player, sq, Region::Surface) else { return Ok(()) };
    let slot = state.unit_index(target).unwrap();
    state.units[slot].damage = -100;
    // Zero power still strikes for two near Panpipes of Pnom. Disable
    // retaliation entirely so this compares the same single strike.
    state.units[slot].disabled = true;
    settle(&mut state);
    let Some(striker) = state.units.iter().filter(|unit| !unit.is_avatar).min_by_key(|unit| unit.id).copied() else { return Ok(()) };
    let attack = Action::AttackUnit { attacker_id: striker.id, target_id: target };
    if state.has_pending_response() || !offers(&state, player).contains(&attack) { return Ok(()); }

    let effects = |state: &GameState| {
        let life = |player| state.avatar_of(player).map(|avatar| avatar.life);
        let mut others: Vec<_> = state.units.iter()
            .filter(|unit| !unit.is_avatar && unit.id != striker.id)
            .map(|unit| format!("{} #{} has {} damage", unit.card.def().name, unit.id, unit.damage))
            .collect();
        others.push(format!("life {:?} and {:?}", life(player), life(1 - player)));
        others.push(format!("{} artifacts", state.artifacts.len()));
        others.sort();
        others
    };
    let mut struck = state.clone();
    strike_unit(&mut struck, striker.id, target);
    settle(&mut struck);
    act(&mut state, attack)?;
    while state.has_pending_response() {
        let stand = [Action::Defend { units: 0 }, Action::StayInFight { stay: true }];
        let Some(stand) = stand.into_iter().find(|reply| offers(&state, state.action_player()).contains(reply)) else { return Ok(()) };
        act(&mut state, stand)?;
    }
    if struck.has_pending_response() { return Ok(()); }
    same(&format!("{} strikes in two ways", striker.card.def().name), &effects(&struck), &effects(&state))
}

/// Spells that say "gain control" differ in how long it lasts, not in what it does.
pub fn every_way_of_taking_control_does_the_same(game: &Scenario) -> Verdict {
    let mut game = game.clone();
    game.active = 0;
    game.pieces.iter_mut().for_each(|piece| piece.dying = false);
    let mut state = game.build();
    // Near the Avatar of player 0, who casts the spell.
    let Some(target) = summon_token_at(&mut state, PLAIN, 1, 1, Region::Surface) else { return Ok(()) };
    settle(&mut state);
    let turn = state.turn;
    let results: Vec<_> = ["Mesmerism", "Betrayal", "Infiltrate"].into_iter().filter_map(|spell| {
        let mut state = state.clone();
        state.players[0].hand = vec![card_by_name(spell).unwrap()];
        let cast = offers(&state, 0).into_iter().find(|action| {
            matches!(action, Action::CastMagic { target_unit, .. } if *target_unit == Some(target))
        })?;
        act(&mut state, cast).ok()?;
        // A Deathrite can end the turn during resolution. At that point
        // Betrayal has expired, while the other two effects can still apply.
        if spell == "Betrayal" && state.turn != turn { return None; }
        // Infiltrate only lasts while the minion has Stealth, and an enemy may see through that.
        let hidden = state.unit_index(target).is_some_and(|slot| state.units[slot].stealth);
        if state.has_pending_response() || spell == "Infiltrate" && !hidden { return None; }
        let mut sides: Vec<_> = state.units.iter().map(|unit| format!("{} #{}: player {}", unit.card.def().name, unit.id, unit.controller)).collect();
        sides.sort();
        Some((spell, sides))
    }).collect();
    results.windows(2).try_for_each(|pair| same(&format!("{} and {} differ", pair[0].0, pair[1].0), &pair[0].1, &pair[1].1))
}
