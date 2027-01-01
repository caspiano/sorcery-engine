//! A realm holds any number of units and artifacts. The engine stores the first 40 units and 16
//! artifacts in place, and one action names up to 16 cards. Neither number may show in the rules.
use sorcery_engine::{
    effects::summon_token_at,
    engine::{Picks, create_game_in_format},
    prelude::*,
    state::{Artifact, Site, Unit},
};

const HERE: u8 = 7;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

/// Player 0's Main Phase, with each site on the other player's side.
fn realm() -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), u8::from(sq >= 5), sq as u8));
    }
    state
}

fn put(state: &mut GameState, name: &str, player: u8, count: usize) -> Vec<u16> {
    (0..count)
        .map(|_| {
            let id = summon_token_at(state, name, player, HERE, Region::Surface).unwrap();
            unit_mut(state, id).entered_turn = 1;
            id
        })
        .collect()
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

#[test]
fn an_area_spell_hits_every_unit_of_a_crowd() {
    let mut state = realm();
    let trolls = put(&mut state, "Bosk Troll", 1, 50);
    let soldiers = put(&mut state, "Foot Soldier", 1, 50);
    let allies = put(&mut state, "Foot Soldier", 0, 20);
    state.players[0].hand.push(card("Murder of Crows"));
    state.gain_mana(0, 20);
    let caster_id = state.players[0].avatar_unit_id;
    let cast = state.actions(Player::P0).into_iter()
        .find(|action| matches!(action, Action::CastMagic { caster_id: id, .. } if *id == caster_id)).unwrap();
    state.apply(Player::P0, cast).unwrap();
    assert!(!state.has_pending_response());
    assert!(trolls.iter().all(|&id| unit(&state, id).damage == 1));
    assert!(soldiers.iter().all(|&id| state.unit_index(id).is_none()));
    assert!(allies.iter().all(|&id| unit(&state, id).damage == 0));
}

#[test]
fn more_units_can_defend_than_one_action_names() {
    let mut state = realm();
    let attacker_id = put(&mut state, "Foot Soldier", 0, 1)[0];
    unit_mut(&mut state, attacker_id).damage = -100;
    let guards = put(&mut state, "Foot Soldier", 1, 50);
    state.apply(Player::P0, Action::AttackSite { attacker_id, sq: HERE }).unwrap();
    let groups = |state: &GameState| -> Vec<usize> {
        state.actions(Player::P1).iter().filter_map(|action| match action {
            Action::Defend { units } => Some(units.len()),
            _ => None,
        }).collect()
    };
    assert!(groups(&state).into_iter().all(|size| size <= 1), "all 50 don't fit in one action");
    for (joined, &unit_id) in guards[..34].iter().enumerate() {
        assert_eq!(state.actions(Player::P1).len(), 1 + 2 * (50 - joined));
        state.apply(Player::P1, Action::ChooseDefender { unit_id }).unwrap();
    }
    assert!(groups(&state).contains(&16), "the rest fit");
    state.apply(Player::P1, Action::Defend { units: Picks::new(&guards[34..]).unwrap() }).unwrap();
    assert!(guards.iter().all(|&id| unit(&state, id).tapped));
    state.apply(Player::P0, Action::AllocateDamage { target_id: guards[49], amount: 1 }).unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, attacker_id).damage, 50 - 100, "each of them strikes");
    assert!(state.unit_index(guards[49]).is_none());
    assert!(guards[..49].iter().all(|&id| unit(&state, id).damage == 0));
}

#[test]
fn every_lance_adds_to_one_strike() {
    let mut state = realm();
    let attacker_id = put(&mut state, "Foot Soldier", 0, 1)[0];
    let target_id = put(&mut state, "Foot Soldier", 1, 1)[0];
    unit_mut(&mut state, target_id).damage = -100;
    for _ in 0..50 {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card("Lance"), owner: 0, controller: 0, sq: HERE, region: Region::Surface,
            carried_by: Some(attacker_id), tapped: false, facing: 0,
        });
    }
    state.apply(Player::P0, Action::AttackUnit { attacker_id, target_id }).unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, target_id).damage, 51 - 100);
    assert!(state.artifacts.is_empty(), "each Lance breaks");
}

#[test]
fn a_crowd_moves_with_its_carrier() {
    let mut state = realm();
    let carrier = put(&mut state, "Beast of Burden", 0, 1)[0];
    let riders = put(&mut state, "Foot Soldier", 0, 90);
    state.apply_cargo(Player::P0, carrier, true, &[], &riders).unwrap();
    let dest = Loc { sq: HERE + 1, region: Region::Surface };
    state.apply(Player::P0, Action::MoveUnit { unit_id: carrier, dest }).unwrap();
    assert!(riders.iter().all(|&id| {
        let rider = unit(&state, id);
        (rider.sq, rider.carried_by) == (dest.sq, Some(carrier))
    }));
}
