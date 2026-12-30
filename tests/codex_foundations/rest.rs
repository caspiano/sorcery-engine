use super::*;
use sorcery_engine::effects::move_unit_to;
use sorcery_engine::engine::check_state_based;
use sorcery_engine::grid::CardinalDirection;

// While a response is outstanding, bring the same passive into range of the
// participant and an idle neighbor. Both are exposed to the same effect.
fn check_activity(state: &mut GameState, watcher: u16, participant: u16, idle: u16) {
    assert!(state.has_pending_response());
    move_unit_to(state, watcher, 11, Region::Surface);
    check_state_based(state);
    assert!(unit(state, idle).is_disabled());
    assert!(
        !unit(state, participant).is_disabled(),
        "active {:?}",
        unit(state, participant).card
    );
}

fn scene() -> (GameState, u16, u16) {
    let mut state = realm(0);
    let idle = put(&mut state, "Foot Soldier", 0, 6);
    let watcher = put(&mut state, "Stone-gaze Gorgons", 1, 19);
    (state, idle, watcher)
}

#[test]
fn a_spellcaster_is_active_until_the_spell_finishes() {
    let (mut state, idle, watcher) = scene();
    let caster_id = put(&mut state, "Adept Illusionist", 0, 6);
    state.players[0].hand.push(card("Waypoint Portal"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    check_activity(&mut state, watcher, caster_id, idle);
    for sq in [6, 18] {
        play(&mut state, Action::ChooseSquare { sq: Some(sq) });
    }
    assert!(unit(&state, caster_id).is_disabled());
}

#[test]
fn a_unit_searching_for_its_namesake_is_active_until_the_last_choice() {
    let (mut state, idle, watcher) = scene();
    let id = put(&mut state, "Adept Illusionist", 0, 6);
    play(&mut state, Action::activate(id, Activation::Search));
    check_activity(&mut state, watcher, id, idle);
    play(&mut state, Action::ChooseFoundCard { card: None });
    assert!(unit(&state, id).is_disabled());
}

#[test]
fn a_new_minion_is_active_while_resolving_its_genesis() {
    let (mut state, idle, watcher) = scene();
    let east = put(&mut state, "Foot Soldier", 1, 7);
    put(&mut state, "Foot Soldier", 1, 5);
    state.players[0].hand.push(card("Screamer"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let id = state
        .units
        .iter()
        .find(|u| u.card == card("Screamer"))
        .unwrap()
        .id;
    check_activity(&mut state, watcher, id, idle);
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(east),
        },
    );
    assert!(!unit(&state, id).is_disabled());
    play(
        &mut state,
        Action::ChooseUnitStep {
            unit_id: east,
            dest: surface(8),
        },
    );
    assert!(unit(&state, id).is_disabled());
}

#[test]
fn a_trigger_source_is_active_while_resolving_its_end_of_turn_ability() {
    let (mut state, idle, watcher) = scene();
    let trolls = put(&mut state, "Tusslin' Trolls", 0, 6);
    let enemy = put(&mut state, "Foot Soldier", 1, 7);
    play(&mut state, Action::EndTurn);
    check_activity(&mut state, watcher, trolls, idle);
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(enemy),
        },
    );
    assert!(state.unit_index(enemy).is_none());
    assert!(unit(&state, trolls).is_disabled());
}

#[test]
fn a_moving_mount_and_rider_become_inactive_together() {
    let mut state = realm(0);
    let mount = put(&mut state, "War Horse", 0, 12);
    let rider = put(&mut state, "Foot Soldier", 0, 12);
    put(&mut state, "Stone-gaze Gorgons", 1, 6);
    let units = 1 << state.unit_index(rider).unwrap();
    play(
        &mut state,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
    play(
        &mut state,
        Action::MoveUnit {
            unit_id: mount,
            dest: surface(11),
        },
    );
    for id in [mount, rider] {
        assert_eq!(unit(&state, id).sq, 11);
        assert!(!unit(&state, id).is_disabled());
    }
    let pass = offers(&state, 0)
        .into_iter()
        .find(|a| matches!(a, Action::ChooseMoveAttack { target: None, .. }))
        .unwrap();
    play(&mut state, pass);
    for id in [mount, rider] {
        assert!(unit(&state, id).is_disabled());
    }
}

#[test]
fn a_grappling_minion_is_active_until_its_optional_strike_finishes() {
    let mut state = realm(0);
    let mover = put(&mut state, "Bosk Troll", 0, 6);
    let watcher = put(&mut state, "Stone-gaze Gorgons", 1, 16);
    state.players[0].hand.push(card("Grapple Shot"));
    let cast = offers(&state, 0).into_iter().find(|action| matches!(action,
        Action::CastMagic { target_unit, .. } if target_unit.is_none() || *target_unit == Some(mover)
    )).unwrap();
    play(&mut state, cast);
    let choose = Action::ChooseUnit { unit_id: mover };
    if offers(&state, 0).contains(&choose) {
        play(&mut state, choose);
    }
    play(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    );
    assert_eq!(unit(&state, mover).sq, 16);
    assert!(!unit(&state, mover).is_disabled());
    assert!(offers(&state, 0).contains(&Action::ChooseTarget {
        target_id: Some(watcher)
    }));
    play(&mut state, Action::ChooseTarget { target_id: None });
    assert!(unit(&state, mover).is_disabled());
}
