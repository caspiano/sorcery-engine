//! Codex, Storyline and Target. Compare different entry orders, both
//! controllers, and the decisions available before an interrupt resolves.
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
fn hunters<const N: usize>(active: u8, owners: [u8; N], casting: bool) -> (GameState, [u16; N]) {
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
            assert!(state.actions(1 - owner).is_empty());
            assert_eq!(state.actions(owner).len(), 2);
            for first in [0, 1] {
                let mut branch = state.clone();
                let action = Action::ChooseUnit {
                    unit_id: ids[first],
                };
                assert!(branch.apply(1 - owner, action).is_err());
                assert!(
                    branch
                        .apply(owner, Action::ChooseUnit { unit_id: 0 })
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
                .actions(0)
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
            assert!(!state.actions(0).contains(&reaction));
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
            !state.actions(0).contains(&Action::ChooseUnit { unit_id }),
            "{unit_id}"
        );
    }
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, above).region, Region::Surface);
}
