use super::*;
use sorcery_engine::engine::check_state_based;

fn defend(state: &GameState, id: u16) -> Action {
    Action::Defend {
        units: 1 << state.unit_index(id).unwrap(),
    }
}

// Attack, Airborne and Stealth. The public action surface must reject a forged
// target before tapping the attacker, including when the target is in reach.
#[test]
fn attacks_require_a_visible_enemy_here_and_airborne_to_reach_a_flier() {
    for active in [0, 1] {
        for flags in 0..32u8 {
            let mut state = realm(active);
            let attacker_id = put(&mut state, "Bosk Troll", active, 6);
            let enemy = flags & 1 != 0;
            let here = flags & 2 != 0;
            let flying = flags & 4 != 0;
            let airborne_target = flags & 8 != 0;
            let hidden = flags & 16 != 0;
            let target_id = put(
                &mut state,
                "Bosk Troll",
                active ^ u8::from(enemy),
                if here { 6 } else { 7 },
            );
            if flying {
                unit_mut(&mut state, attacker_id).extra_keywords = Keywords(Keywords::AIRBORNE);
            }
            if airborne_target {
                unit_mut(&mut state, target_id).extra_keywords = Keywords(Keywords::AIRBORNE);
            }
            unit_mut(&mut state, target_id).stealth = hidden;
            let action = Action::AttackUnit {
                attacker_id,
                target_id,
            };
            if enemy && here && !hidden && (flying || !airborne_target) {
                play(&mut state, action);
                assert!(state.unit_index(attacker_id).is_none());
                assert!(state.unit_index(target_id).is_none());
            } else {
                refused(&state, active, action);
            }
        }
    }
}

#[test]
fn grounded_defenders_can_join_airborne_attacks_on_a_unit_or_site() {
    for active in [0, 1] {
        for site in [false, true] {
            let mut state = realm(active);
            let attacker_id = put(&mut state, "Grain Sparrow", active, 6);
            let guard = put(&mut state, "Bosk Troll", 1 - active, 7);
            let target = if site {
                state.sites[6] = Some(Site::played(card("Valley"), 1 - active, 6));
                Action::AttackSite { attacker_id, sq: 6 }
            } else {
                let target_id = put(&mut state, "Grain Sparrow", 1 - active, 6);
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                }
            };
            let join = defend(&state, guard);
            play(&mut state, target);
            play(&mut state, join);
            if !site {
                play(&mut state, Action::StayInFight { stay: false });
            }
            assert_eq!(unit(&state, guard).sq, 6);
            assert!(unit(&state, guard).tapped);
            assert!(state.unit_index(attacker_id).is_none());
            assert_eq!(state.avatar_of(1 - active).unwrap().life, 20);
        }
    }
}

#[test]
fn unopposed_site_attacks_cost_life_only_to_the_enemy_and_finish_at_zero_power() {
    for active in [0, 1] {
        for power in 0..=5 {
            let mut state = realm(active);
            let attacker_id = put(&mut state, "Bosk Troll", active, 6);
            let printed = state.unit_attack(unit(&state, attacker_id));
            unit_mut(&mut state, attacker_id).power_mod = i8::try_from(power - printed).unwrap();
            let attack = Action::AttackSite { attacker_id, sq: 6 };
            refused(&state, active, attack);
            state.sites[6] = Some(Site::played(card("Valley"), 1 - active, 6));
            play(&mut state, attack);
            assert!(state.sites[6].unwrap().successfully_attacked);
            assert_eq!(state.avatar_of(active).unwrap().life, 20);
            assert_eq!(state.avatar_of(1 - active).unwrap().life, 20 - power);
            assert!(unit(&state, attacker_id).tapped);
        }
    }
}

// At Rest. Only minions already at the attacked location are disabled by
// the Basilisk at declaration. An approaching guard finishes moving first.
#[test]
fn an_arriving_defender_strikes_before_the_basilisk_disables_it_at_rest() {
    for active in [0, 1] {
        let mut state = realm(active);
        let here = put(&mut state, "Foot Soldier", 1 - active, 7);
        let side = put(&mut state, "Bosk Troll", 1 - active, 6);
        let attacker_id = put(&mut state, "Hillock Basilisk", active, 7);
        state.sites[7] = Some(Site::played(card("Valley"), 1 - active, 7));
        check_state_based(&mut state);
        assert!(unit(&state, here).is_disabled());
        assert!(!unit(&state, side).is_disabled());
        let (stationary, arriving) = (defend(&state, here), defend(&state, side));
        play(&mut state, Action::AttackSite { attacker_id, sq: 7 });
        refused(&state, 1 - active, stationary);
        play(&mut state, arriving);
        assert!(
            state.unit_index(attacker_id).is_none(),
            "the moving guard strikes for three"
        );
        assert!(state.unit_index(side).is_none());
        assert_eq!(state.avatar_of(1 - active).unwrap().life, 20);
    }
}
