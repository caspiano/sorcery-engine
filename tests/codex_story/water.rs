//! Call of the Sea takes a group of steps before it submerges the occupants.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::DamageOrigin;

fn basin(protected: bool) -> GameState {
    let mut state = realm();
    for sq in [0, 4, 6, 10, 15] {
        site(&mut state, "Pond", 0, sq);
    }
    if protected {
        state.sites[1] = None;
        state.players[0].hand.push(card("Humming Hummocks"));
        play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
    }
    state
}

fn call(state: &mut GameState, player: u8) {
    if player == 1 {
        for sq in [16, 17, 18, 19] {
            site(state, "Pond", 1, sq);
        }
        state.active_player = 1;
        state.gain_mana(1, 20);
    }
    let caster_id = state.players[usize::from(player)].avatar_unit_id;
    state.players[usize::from(player)]
        .hand
        .push(card("Call of the Sea"));
    play(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(6),
            target_unit: None,
        },
    );
}

fn mounted(state: &mut GameState) -> (u16, u16) {
    let mount = veteran(state, "War Horse", 0, 5);
    let rider = veteran(state, "Bosk Troll", 0, 5);
    let units = 1u64 << state.unit_index(rider).unwrap();
    play(
        state,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    (mount, rider)
}

// §195.2 and Humming Hummocks FAQ. The protection moves with the area
// of the site. Square 11 is outside that area, square 6 is inside.
#[test]
fn call_rechecks_protection_after_each_step_and_before_submersion() {
    for player in [0, 1] {
        for start in [5, 6, 7, 11] {
            for protected in [false, true] {
                let mut state = basin(protected);
                let id = veteran(&mut state, "Coral-Reef Kelpie", 0, start);
                call(&mut state, player);
                let kelpie = unit(&state, id);
                let expected = if protected {
                    (if start == 11 { 6 } else { start }, Region::Surface)
                } else {
                    (6, Region::Underwater)
                };
                assert_eq!(
                    (kelpie.sq, kelpie.region),
                    expected,
                    "caster {player}, start {start}, protected {protected}"
                );
                assert!(!state.has_pending_response());
            }
        }
    }
}

// Call targets the site. The Amulet prevents magic from targeting or
// damaging its bearer, so the step and forced submersion still happen.
#[test]
fn the_amulet_does_not_stop_call_from_moving_an_untargeted_bearer() {
    let mut state = basin(false);
    let kelpie = veteran(&mut state, "Coral-Reef Kelpie", 0, 5);
    conjure_artifact_for(
        &mut state,
        "Amulet of Niniane",
        0,
        5,
        Region::Surface,
        Some(kelpie),
    );
    call(&mut state, 1);
    let unit = unit(&state, kelpie);
    assert_eq!((unit.sq, unit.region), (6, Region::Underwater));
    assert_eq!(state.artifacts[0].carried_by, Some(kelpie));
    assert_eq!(state.artifacts[0].region, Region::Underwater);
    assert!(!state.has_pending_response());
}

#[test]
fn a_protected_mount_and_passenger_stay_together_outside_the_pond() {
    for player in [0, 1] {
        let mut state = basin(true);
        let (mount, rider) = mounted(&mut state);
        call(&mut state, player);
        for id in [mount, rider] {
            let unit = unit(&state, id);
            assert_eq!((unit.sq, unit.region), (5, Region::Surface));
        }
        assert_eq!(unit(&state, rider).carried_by, Some(mount));
        assert!(!state.has_pending_response());
    }
}

// §§45.3–4 and 195.2. An enemy carrier is free to move even while the
// passenger is protected. From square 11 they only separate at the dive.
#[test]
fn a_captive_leaves_an_unprotected_carrier_when_call_cannot_move_it() {
    for start in [5, 6, 11] {
        let mut state = basin(true);
        state.active_player = 1;
        let carrier = veteran(&mut state, "Bodach Bogeyman", 1, start);
        let captive = veteran(&mut state, "Foot Soldier", 0, start);
        conjure_artifact_for(
            &mut state,
            "All-terrain Vestments",
            1,
            start,
            Region::Surface,
            Some(carrier),
        );
        let units = 1u64 << state.unit_index(captive).unwrap();
        play(
            &mut state,
            Action::PickUpCargo {
                unit_id: carrier,
                units,
                artifacts: 0,
            },
        );
        assert_eq!(unit(&state, captive).carried_by, Some(carrier));
        assert!(unit(&state, captive).is_disabled());
        call(&mut state, 1);
        let bogeyman = unit(&state, carrier);
        assert_eq!((bogeyman.sq, bogeyman.region), (6, Region::Underwater));
        let soldier = unit(&state, captive);
        let last_surface = if start == 5 { 5 } else { 6 };
        assert_eq!(
            (soldier.sq, soldier.region),
            (last_surface, Region::Surface)
        );
        assert!(soldier.carried_by.is_none() && !soldier.is_disabled());
        assert!(!state.has_pending_response());
    }
}

// §§57.1, 235.1 and 236.1. Both arrivals interrupt the spell. The
// Shark's controller chooses their order before either fight starts.
#[test]
fn a_shark_orders_both_arrivals_while_call_is_still_on_the_storyline() {
    let mut state = basin(false);
    let (mount, rider) = mounted(&mut state);
    let shark = veteran(&mut state, "Giant Shark", 1, 6);
    call(&mut state, 0);
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.actions(Player::P1).len(), 2);
    for id in [mount, rider] {
        let unit = unit(&state, id);
        assert_eq!((unit.sq, unit.region, unit.damage), (6, Region::Surface, 0));
    }
    assert_eq!(unit(&state, shark).damage, 0);
    assert!(state.players[0].cemetery.is_empty());
    for (first, second) in [(mount, rider), (rider, mount)] {
        let mut branch = state.clone();
        let order = Action::ChooseUnit { unit_id: first };
        assert!(branch.apply(Player::P0, order).is_err());
        assert!(
            branch
                .apply(Player::P1, Action::ChooseUnit { unit_id: shark })
                .is_err()
        );
        assert_eq!(branch.actions(Player::P1), state.actions(Player::P1));
        play(&mut branch, order);
        assert!(branch.unit_index(shark).is_none());
        assert!(branch.unit_index(rider).is_none());
        assert!(branch.unit_index(mount).is_none());
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [
                unit(&state, first).card,
                unit(&state, second).card,
                card("Call of the Sea")
            ]
        );
        assert!(!branch.has_pending_response());
    }
}

// §229.1 and Adtonitum FAQ. Additional movement remains after the first
// step. The stop only occurs when the group has moved underwater.
#[test]
fn adtonitum_stops_underwater_before_call_finishes() {
    let mut state = basin(false);
    let angel = veteran(&mut state, "Adtonitum", 1, 5);
    conjure_artifact_for(
        &mut state,
        "All-terrain Vestments",
        1,
        5,
        Region::Surface,
        Some(angel),
    );
    let kelpie = veteran(&mut state, "Coral-Reef Kelpie", 0, 6);
    call(&mut state, 0);
    for id in [angel, kelpie] {
        let unit = unit(&state, id);
        assert_eq!((unit.sq, unit.region), (6, Region::Underwater));
    }
    let choices = [false, true].map(|deal| Action::ChooseDamage {
        origin: DamageOrigin::Unit(angel),
        deal,
    });
    assert_eq!(state.actions(Player::P1), choices);
    assert!(state.players[0].cemetery.is_empty());
    for (deal, choice) in [false, true].into_iter().zip(choices) {
        let mut branch = state.clone();
        play(&mut branch, choice);
        assert_eq!(branch.unit_index(kelpie).is_none(), deal);
        assert_eq!(
            branch.players[0].cemetery.last(),
            Some(&card("Call of the Sea"))
        );
        assert!(!branch.has_pending_response());
    }
}
