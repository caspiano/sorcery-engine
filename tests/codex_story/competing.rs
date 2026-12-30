//! Codex, Storyline and Target. Compare different entry orders, both
//! controllers, and the decisions available before an interrupt resolves.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::check_state_based;

fn valleys(active: u8) -> GameState {
    let mut state = realm_with_avatar("Sorcerer");
    state.active_player = active;
    for sq in 0..20 {
        site(&mut state, "Valley", active, sq);
    }
    state.gain_mana(active, 20);
    state
}

fn summon(state: &mut GameState, name: &str) {
    state.players[state.active_player as usize]
        .hand
        .push(card(name));
    play(
        state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
}

// The Giant Shark FAQ includes allies and summons. While the Sister is
// nearby the hunters can enter the Pond without fighting one another.
fn pond<const N: usize>(active: u8, owners: [u8; N]) -> (GameState, [u16; N]) {
    let mut state = valleys(active);
    site(&mut state, "Pond", active, 6);
    let sister = veteran(&mut state, "Sister Stefánia", active, 7);
    let ids = owners.map(|owner| {
        let id = veteran(&mut state, "Giant Shark", owner, 6);
        check_state_based(&mut state);
        assert!(unit(&state, id).silenced);
        id
    });
    play(&mut state, step(sister, 8));
    assert!(ids.iter().all(|&id| !unit(&state, id).silenced));
    (state, ids)
}

fn hunters<const N: usize>(active: u8, owners: [u8; N], casting: bool) -> (GameState, [u16; N]) {
    let (mut state, ids) = pond(active, owners);
    if casting {
        summon(&mut state, "Amazon Warriors");
    } else {
        let prey = veteran(&mut state, "Amazon Warriors", active, 1);
        play(&mut state, step(prey, 6));
    }
    (state, ids)
}

fn first_shark_trades_with_the_warriors(state: &GameState, first: u16, survivors: &[u16]) {
    assert!(!state.has_pending_response());
    assert!(
        state
            .units
            .iter()
            .all(|u| u.card != card("Amazon Warriors"))
    );
    assert!(
        state.unit_index(first).is_none(),
        "first Shark {first} should have fought"
    );
    for &id in survivors {
        assert_eq!(unit(state, id).damage, 0);
    }
}

// RB26.10 pp. 31, 37. The non-active player resolves first for a cast
// or a step, regardless of which hunter entered the realm first.
#[test]
fn the_nonactive_players_shark_fights_first_on_movement_and_summon() {
    for casting in [false, true] {
        for active in [0, 1] {
            for owners in [[0, 1], [1, 0]] {
                let (state, ids) = hunters(active, owners, casting);
                let first = usize::from(owners[0] == active);
                first_shark_trades_with_the_warriors(&state, ids[first], &[ids[1 - first]]);
            }
        }
    }
}

// The same player controls both competing events and chooses either
// hunter to fight first. No damage precedes this choice.
#[test]
fn the_hunters_controller_can_choose_either_shark_to_fight_first() {
    for casting in [false, true] {
        for owner in [0, 1] {
            let (state, ids) = hunters(0, [owner, owner], casting);
            assert_eq!(state.action_player(), owner);
            assert!(state.actions(Player::try_from(1 - owner).unwrap()).is_empty());
            assert_eq!(state.actions(Player::try_from(owner).unwrap()).len(), 2);
            let prey = state
                .units
                .iter()
                .find(|u| u.card == card("Amazon Warriors"))
                .unwrap();
            assert_eq!(
                state.choice_purpose(state.actions(Player::try_from(owner).unwrap())[0]),
                Some(sorcery_engine::engine::ChoicePurpose::OrderHunters { target_id: prey.id })
            );
            for first in [0, 1] {
                let mut branch = state.clone();
                let action = Action::ChooseUnit {
                    unit_id: ids[first],
                };
                assert!(branch.apply(Player::try_from(1 - owner).unwrap(), action).is_err());
                assert!(
                    branch
                        .apply(Player::try_from(owner).unwrap(), Action::ChooseUnit { unit_id: 0 })
                        .is_err()
                );
                play(&mut branch, action);
                first_shark_trades_with_the_warriors(&branch, ids[first], &[ids[1 - first]]);
            }
        }
    }
}

#[test]
fn both_players_order_their_hunters_before_the_first_fight() {
    for active in [0, 1] {
        let other = 1 - active;
        let (mut state, [a, b, c, d]) = hunters(active, [active, other, active, other], false);
        assert_eq!(state.action_player(), other);
        play(&mut state, Action::ChooseUnit { unit_id: d });
        assert_eq!(state.action_player(), active);
        assert!(
            state
                .units
                .iter()
                .any(|u| u.card == card("Amazon Warriors"))
        );
        assert!(state.units.iter().all(|u| u.damage == 0));
        play(&mut state, Action::ChooseUnit { unit_id: c });
        first_shark_trades_with_the_warriors(&state, d, &[a, b, c]);
    }
}

// Codex, Summon and Oversized Units. All four portions enter sites,
// including the portion opposite the anchor.
#[test]
fn a_shark_fights_a_summoned_giant_at_any_of_its_four_portions() {
    for pond in [6, 7, 11, 12] {
        let mut state = valleys(0);
        site(&mut state, "Pond", 0, pond);
        let shark = veteran(&mut state, "Giant Shark", 1, pond);
        summon(&mut state, "Mountain Giant");
        assert!(!state.has_pending_response());
        assert!(state.unit_index(shark).is_none(), "Pond at {pond}");
        let giant = state
            .units
            .iter()
            .find(|u| u.card == card("Mountain Giant"))
            .unwrap();
        assert_eq!(giant.damage, 5);
        assert_eq!(giant.sq, 6);
    }
}

fn buried_ally(state: &mut GameState, sq: u8) {
    summon_token_at(state, "Cave Trolls", 0, sq, Region::Underground).unwrap();
}

#[test]
fn grasping_ground_can_drag_a_giant_by_any_portion_above_the_ally() {
    for sq in [6, 7, 11, 12] {
        let mut state = valleys(0);
        buried_ally(&mut state, sq);
        let giant = veteran(&mut state, "Mountain Giant", 1, 6);
        let bystander = veteran(&mut state, "Bosk Troll", 1, 8);
        cast(&mut state, "Grasping Ground", None, None);
        assert!(
            !state
                .actions(Player::P0)
                .contains(&Action::ChooseUnit { unit_id: bystander })
        );
        play(&mut state, Action::ChooseUnit { unit_id: giant });
        assert!(state.unit_index(giant).is_none(), "burrowed at {sq}");
        assert_eq!(unit(&state, bystander).region, Region::Surface);
    }
}

// Codex, Target and the Grasping Ground FAQ. The caster must bind all
// selected targets before a cast reaction. A lost target cannot be
// replaced by another minion that is still above the same ally.
#[test]
fn grasping_ground_binds_each_target_before_the_ring_can_remove_one() {
    for lost in [0, 1] {
        let mut state = valleys(0);
        let caster = state.players[0].avatar_unit_id;
        conjure_artifact_for(
            &mut state,
            "Ring of Morrigan",
            0,
            2,
            Region::Surface,
            Some(caster),
        );
        let pairs = [6, 8].map(|sq| {
            buried_ally(&mut state, sq);
            let victim = veteran(&mut state, "Foot Soldier", 1, sq);
            let spare = veteran(&mut state, "Cave Trolls", 1, sq);
            (victim, spare)
        });
        cast(&mut state, "Grasping Ground", None, None);
        let reaction = Action::ChooseTarget {
            target_id: Some(pairs[lost].0),
        };
        for (victim, _) in pairs {
            assert!(!state.actions(Player::P0).contains(&reaction));
            play(&mut state, Action::ChooseUnit { unit_id: victim });
            assert_eq!(unit(&state, victim).region, Region::Surface);
        }
        play(&mut state, reaction);
        assert!(!state.has_pending_response());
        for (victim, spare) in pairs {
            assert!(state.unit_index(victim).is_none());
            assert_eq!(unit(&state, spare).region, Region::Surface);
        }
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            [card("Grasping Ground")]
        );
    }
}

// Codex, Simultaneous Effects. "Each" requires the second choice before
// anything is dragged. Both survivors change region with the same spell.
#[test]
fn grasping_ground_moves_no_target_until_the_last_choice_is_bound() {
    let mut state = valleys(0);
    let [first, second] = [6, 8].map(|sq| {
        buried_ally(&mut state, sq);
        veteran(&mut state, "Cave Trolls", 1, sq)
    });
    cast(&mut state, "Grasping Ground", None, None);
    play(&mut state, Action::ChooseUnit { unit_id: first });
    for id in [first, second] {
        assert_eq!(unit(&state, id).region, Region::Surface);
    }
    play(&mut state, Action::ChooseUnit { unit_id: second });
    for id in [first, second] {
        assert_eq!(unit(&state, id).region, Region::Underground);
    }
    assert!(!state.has_pending_response());
}

// The Grasping Ground FAQ makes the caster responsible for targeting.
// An underground caster cannot reach the surface. Other buried units
// share its region but are not above it, so none can be dragged.
#[test]
fn grasping_ground_cannot_drag_units_already_below_ground() {
    let mut state = valleys(0);
    let caster_id = summon_token_at(&mut state, "Cave Trolls", 0, 6, Region::Underground).unwrap();
    conjure_artifact_for(
        &mut state,
        "Merlin's Staff",
        0,
        6,
        Region::Underground,
        Some(caster_id),
    );
    let other = summon_token_at(&mut state, "Cave Trolls", 1, 6, Region::Underground).unwrap();
    let above = veteran(&mut state, "Cave Trolls", 1, 6);
    state.players[0].hand.push(card("Grasping Ground"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    for unit_id in [above, other, caster_id] {
        assert!(
            !state.actions(Player::P0).contains(&Action::ChooseUnit { unit_id }),
            "{unit_id}"
        );
    }
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, above).region, Region::Surface);
}

// There are four events, not two. Order both hunts by the same Shark
// first, even though the first fight kills that Shark. Only the second
// hunter can then fight the steed. Submit each declaration as a client.
#[test]
fn two_hunters_can_interleave_their_pursuits_of_a_mount_and_rider() {
    use sorcery_engine::engine::ChoicePurpose;
    use sorcery_engine::session::{Choice, Session};
    let (mut state, [a, b]) = pond(0, [1, 1]);
    let mount = veteran(&mut state, "Phantom Steed", 0, 1);
    let rider = veteran(&mut state, "Amazon Warriors", 0, 1);
    let units = 1 << state.unit_index(rider).unwrap();
    play(
        &mut state,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    play(&mut state, step(mount, 6));
    let choose = |source_id, target_id| Action::OrderPursuit {
        source_id,
        target_id,
    };
    assert!(state.apply(Player::P1, choose(mount, a)).is_err());
    for (first, last) in [(a, b), (b, a)] {
        let mut host = Session::from_study_state(state.clone());
        let owner = 1.try_into().unwrap();
        for (count, action) in [
            (4, choose(first, rider)),
            (3, choose(first, mount)),
            (2, Action::ChooseUnit { unit_id: mount }),
        ] {
            let request = host.decision(owner).unwrap();
            assert_eq!(host.check_projection(&request), Ok(()));
            let view = request.observation();
            assert_eq!(view.visible_choices.len(), count);
            if count == 2 {
                assert_eq!(
                    view.choice_purpose,
                    Some(ChoicePurpose::OrderPursuit { source_id: last })
                );
            }
            let choice = view
                .visible_choices
                .iter()
                .position(|&a| a == action)
                .unwrap();
            host.submit(owner, &request, Choice::Visible(choice))
                .unwrap();
        }
        let branch = host.state();
        for id in [first, mount, rider] {
            assert!(branch.unit_index(id).is_none());
        }
        assert_eq!(unit(branch, last).damage, 2);
        assert!(!branch.has_pending_response());
    }
}

// Book of Blessings sees exactly one selected allied minion even when a
// different ally declines to drag. The decline belongs to that ally.
#[test]
fn declining_one_drag_leaves_the_other_bound_to_its_own_ally() {
    for take in [0, 1] {
        let mut state = valleys(0);
        let caster = state.players[0].avatar_unit_id;
        conjure_artifact_for(
            &mut state,
            "Book of Blessings",
            0,
            2,
            Region::Surface,
            Some(caster),
        );
        let victims = [6, 8].map(|sq| {
            buried_ally(&mut state, sq);
            veteran(&mut state, "Cave Trolls", 0, sq)
        });
        cast(&mut state, "Grasping Ground", None, None);
        for (i, unit_id) in victims.into_iter().enumerate() {
            let selection = Action::ChooseUnit { unit_id };
            assert!(state.actions(Player::P0).contains(&selection));
            play(
                &mut state,
                if take == i {
                    selection
                } else {
                    Action::ChooseEntity { entity_id: None }
                },
            );
        }
        assert!(!state.has_pending_response());
        assert_eq!(unit(&state, victims[1 - take]).region, Region::Surface);
        assert!(!unit(&state, victims[1 - take]).ward);
        assert_eq!(unit(&state, victims[take]).region, Region::Underground);
        assert!(unit(&state, victims[take]).ward);
    }
}

// The Orb copies the declared spell. It may use different targets for
// that same set of actors before the original spell starts resolving.
#[test]
fn an_orb_can_retarget_the_chosen_drag_without_reviving_a_declined_drag() {
    use sorcery_engine::engine::{CastDeclaration, CastTarget};
    let mut state = valleys(0);
    conjure_artifact_for(
        &mut state,
        "Orb of Ba'al Berith",
        0,
        2,
        Region::Surface,
        None,
    );
    buried_ally(&mut state, 6);
    buried_ally(&mut state, 8);
    let ignored = veteran(&mut state, "Cave Trolls", 1, 6);
    let first = veteran(&mut state, "Cave Trolls", 1, 8);
    let second = veteran(&mut state, "Cave Trolls", 1, 8);
    cast(&mut state, "Grasping Ground", None, None);
    play(&mut state, Action::ChooseEntity { entity_id: None });
    play(&mut state, Action::ChooseUnit { unit_id: first });
    let retarget = |id| Action::ChooseCast {
        declaration: CastDeclaration::New {
            origin: None,
            target: CastTarget::Magic {
                target_sq: None,
                target_unit: Some(id),
            },
        },
    };
    assert!(!state.actions(Player::P0).contains(&retarget(ignored)));
    assert!(state.actions(Player::P0).contains(&Action::ChooseCast {
        declaration: CastDeclaration::KeepTargets
    }));
    play(&mut state, retarget(second));
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, first).region, Region::Underground);
    assert_eq!(unit(&state, second).region, Region::Underground);
    assert_eq!(unit(&state, ignored).region, Region::Surface);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        [card("Grasping Ground")]
    );
}

// Codex, Movement on the Storyline. A Giant occupies all four of this
// body's sites at once. A hunter that is already there has zero steps
// to take. Its Ward lets us inspect where it actually fought.
#[test]
fn a_shark_already_sharing_a_portion_of_the_summoned_giant_stays_put() {
    for (start, contact) in [(6, 6), (7, 7), (11, 11), (12, 12), (8, 7), (13, 12)] {
        let mut state = valleys(0);
        for sq in [6, 7, 11, 12, start] {
            site(&mut state, "Pond", 0, sq);
        }
        let shark = veteran(&mut state, "Giant Shark", 1, start);
        unit_mut(&mut state, shark).ward = true;
        summon(&mut state, "Mountain Giant");
        assert!(!state.has_pending_response());
        let giant = state
            .units
            .iter()
            .find(|u| u.card == card("Mountain Giant"))
            .unwrap();
        assert_eq!(giant.damage, 5, "once per arriving unit");
        assert!(!unit(&state, shark).ward);
        assert_eq!(unit(&state, shark).sq, contact);
    }
}

// A single buried ally may choose a target over any of its portions.
// Dwarven Digging Team provides Burrowing for the giant at all four.
#[test]
fn an_oversized_burrowed_ally_declares_exactly_one_target_via_the_session() {
    use sorcery_engine::engine::ChoicePurpose;
    use sorcery_engine::session::{Choice, Session};
    let mut state = valleys(0);
    veteran(&mut state, "Dwarven Digging Team", 0, 1);
    let giant = veteran(&mut state, "Mountain Giant", 0, 6);
    assert!(sorcery_engine::effects::burrow_minion(&mut state, 0, giant));
    check_state_based(&mut state);
    assert_eq!(unit(&state, giant).region, Region::Underground);
    let victims = [6, 7, 11, 12].map(|sq| veteran(&mut state, "Cave Trolls", 1, sq));
    let outsider = veteran(&mut state, "Cave Trolls", 1, 8);
    cast(&mut state, "Grasping Ground", None, None);
    assert!(
        state
            .apply(Player::P0, Action::ChooseUnit { unit_id: outsider })
            .is_err()
    );
    for id in victims {
        let mut host = Session::from_study_state(state.clone());
        let request = host.decision(0.try_into().unwrap()).unwrap();
        assert_eq!(host.check_projection(&request), Ok(()));
        let view = request.observation();
        assert_eq!(
            view.choice_purpose,
            Some(ChoicePurpose::AssignTarget { unit_id: giant })
        );
        assert_eq!(view.visible_choices.len(), 5);
        let choice = view
            .visible_choices
            .iter()
            .position(|&a| a == Action::ChooseUnit { unit_id: id })
            .unwrap();
        host.submit(0.try_into().unwrap(), &request, Choice::Visible(choice))
            .unwrap();
        assert!(!host.state().has_pending_response());
        for other in victims {
            assert_eq!(
                unit(host.state(), other).region == Region::Underground,
                other == id
            );
        }
    }
}
