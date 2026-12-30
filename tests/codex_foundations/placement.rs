use super::*;
use sorcery_engine::ecs::relocate::{Relocation, plan_move};
use sorcery_engine::effects::{
    banish_minion, bounce_minion, burrow_minion, kill_minion, move_unit_to, sacrifice_minion,
    try_move_unit_to,
};
use sorcery_engine::engine::check_state_based;

const FORBIDDEN: [Region; 3] = [Region::Underground, Region::Underwater, Region::Void];

// Avatar Characteristics. The same region rule applies to planning a step,
// resolving a forced move, carrying a passenger and selecting a teleport.
#[test]
fn avatar_placement_rejects_non_surface_regions_before_commit() {
    for seat in [0, 1] {
        let state = realm(seat);
        let avatar = state.players[usize::from(seat)].avatar_unit_id;
        let id = avatar.try_into().unwrap();
        for (sq, region) in [
            (6, Region::Underground),
            (7, Region::Underwater),
            (8, Region::Void),
        ] {
            let mut branch = state.clone();
            if region == Region::Void {
                branch.sites[usize::from(sq)] = None;
            }
            let dest = Loc { sq, region }.try_into().unwrap();
            for kind in [Relocation::OwnStep, Relocation::Forced] {
                assert!(
                    plan_move(&mut branch, id, dest, kind).is_err(),
                    "{seat} {kind:?} {region:?}"
                );
            }
            assert!(try_move_unit_to(&mut branch, id, dest).is_err());
            move_unit_to(&mut branch, avatar, sq, region);
            assert_eq!(unit(&branch, avatar).region, Region::Surface);
            assert_eq!(unit(&branch, avatar).sq, unit(&state, avatar).sq);
        }
    }
}

#[test]
fn ordinary_minion_exit_effects_cannot_remove_an_avatar() {
    for seat in [0, 1] {
        let state = realm(seat);
        let avatar = state.players[usize::from(seat)].avatar_unit_id;
        let effects: [fn(&mut GameState, u16); 6] = [
            kill_minion,
            sacrifice_minion,
            bounce_minion,
            |s, id| banish_minion(s, id, false),
            |s, id| banish_minion(s, id, true),
            |s, id| {
                let enemy = 1 - unit(s, id).controller;
                burrow_minion(s, enemy, id);
            },
        ];
        for effect in effects {
            let mut branch = state.clone();
            effect(&mut branch, avatar);
            check_state_based(&mut branch);
            assert_eq!(branch.avatar_of(seat).unwrap().id, avatar);
            let after = unit(&branch, avatar);
            assert!(after.is_avatar && after.is_alive());
            assert_eq!(
                (after.sq, after.region),
                (unit(&state, avatar).sq, Region::Surface)
            );
        }
    }
}

#[test]
fn a_carried_avatar_stays_behind_at_every_non_surface_destination() {
    for seat in [0, 1] {
        for region in FORBIDDEN {
            let mut state = realm(seat);
            let avatar = state.players[usize::from(seat)].avatar_unit_id;
            let sq = unit(&state, avatar).sq;
            let horse = put(&mut state, "War Horse", seat, sq);
            let slot = state.unit_index(avatar).unwrap();
            play(
                &mut state,
                Action::PickUpCargo {
                    unit_id: horse,
                    artifacts: 0,
                    units: 1 << slot,
                },
            );
            let dest = if region == Region::Underwater { 7 } else { 6 };
            if region == Region::Void {
                state.sites[usize::from(dest)] = None;
            }
            move_unit_to(&mut state, horse, dest, region);
            assert_eq!(
                (unit(&state, horse).sq, unit(&state, horse).region),
                (dest, region)
            );
            let passenger = unit(&state, avatar);
            assert_eq!(
                (passenger.sq, passenger.region, passenger.carried_by),
                (sq, Region::Surface, None)
            );
        }
    }
}

fn flank(state: &mut GameState, seat: u8) -> u16 {
    let avatar = state.players[usize::from(seat)].avatar_unit_id;
    state.players[usize::from(seat)]
        .hand
        .push(card("Flanking Maneuver"));
    play(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq: None,
            target_unit: None,
        },
    );
    // A single occupied origin is selected automatically.
    avatar
}

// Flanking Maneuver FAQ allows a knight's move across regions. Permission
// applies to each ally separately, even when a minion and Avatar start together.
#[test]
fn flanking_offers_exactly_the_surface_knights_moves_to_a_lone_avatar() {
    for seat in [0, 1] {
        for origin in 0u8..20 {
            let mut state = realm(seat);
            let avatar = state.players[usize::from(seat)].avatar_unit_id;
            unit_mut(&mut state, avatar).sq = origin;
            flank(&mut state, seat);
            let choices = offers(&state, seat);
            let mut expected = 0;
            for dest in 0u8..20 {
                let dx = (dest % 5).abs_diff(origin % 5);
                let dy = (dest / 5).abs_diff(origin / 5);
                if dx * dy == 2 {
                    expected += 1;
                    assert!(choices.contains(&Action::ChooseDestination {
                        dest: surface(dest)
                    }));
                }
            }
            assert_eq!(
                choices.len(),
                expected,
                "origin {origin}, choices {choices:?}"
            );
        }
    }
}

#[test]
fn choosing_an_ally_for_a_cross_region_teleport_filters_each_passenger() {
    for region in FORBIDDEN {
        let mut state = realm(0);
        let companion = put(&mut state, "Bosk Troll", 0, 2);
        match region {
            Region::Underwater => state.sites[9] = Some(Site::played(card("Stream"), 0, 9)),
            Region::Void => state.sites[9] = None,
            _ => {}
        }
        let avatar = flank(&mut state, 0);
        play(
            &mut state,
            Action::ChooseDestination {
                dest: Loc { sq: 9, region },
            },
        );
        refused(&state, 0, Action::ChooseUnit { unit_id: avatar });
        play(&mut state, Action::ChooseUnit { unit_id: companion });
        assert_eq!(unit(&state, avatar).sq, 2);
    }
}
