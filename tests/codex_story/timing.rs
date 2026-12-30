use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{
    Activation, CardinalDirection, WardBearer, check_state_based, strike_unit,
};

// Codex, Stealth. The mark is created on entry. Losing the ability after
// entry does not remove an existing mark.
#[test]
fn stealth_is_a_mark_from_entry_until_interaction() {
    let mut state = realm();
    state.players[0].hand.push(card("Sneak Thief"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let id = state
        .units
        .iter()
        .find(|u| u.card == card("Sneak Thief"))
        .unwrap()
        .id;
    assert!(unit(&state, id).stealth);
    veteran(&mut state, "Sisters of Silence", 1, 6);
    check_state_based(&mut state);
    assert!(unit(&state, id).silenced);
    assert!(unit(&state, id).stealth);
    let target = veteran(&mut state, "Brown Bears", 1, 7);
    strike_unit(&mut state, id, target);
    assert!(!unit(&state, id).stealth);
}

#[test]
fn an_animated_artifact_cannot_keep_marks_through_deanimation() {
    let mut state = realm();
    site(&mut state, "Infusion Factory", 0, 5);
    conjure_artifact_for(&mut state, "Sword and Shield", 0, 6, Region::Surface, None);
    let id = state.artifacts[0].id;
    check_state_based(&mut state);
    cast(&mut state, "Bless", None, Some(id));
    cast(&mut state, "Fade", None, Some(id));
    assert!(unit(&state, id).stealth);
    assert!(unit(&state, id).ward);
    site(&mut state, "Valley", 0, 5);
    check_state_based(&mut state);
    assert!(state.unit_index(id).is_none());
    site(&mut state, "Infusion Factory", 0, 5);
    check_state_based(&mut state);
    assert!(!unit(&state, id).stealth);
    assert!(!unit(&state, id).ward);
}

// Codex, Stealth / When exactly is "after"? The search itself doesn't
// interact with the realm. Keep the mark visible until the ability finishes.
#[test]
fn a_special_ability_waits_for_the_last_search_decision_before_breaking_stealth() {
    let mut state = realm();
    let id = veteran(&mut state, "Adept Illusionist", 0, 7);
    unit_mut(&mut state, id).stealth = true;
    play(
        &mut state,
        Action::ActivateAbility {
            source_id: id,
            ability: Activation::Search,
        },
    );
    assert!(state.actions(Player::P0).contains(&Action::SearchSpellbook));
    assert!(unit(&state, id).stealth, "the search has not begun yet");
    play(&mut state, Action::SearchSpellbook);
    assert!(unit(&state, id).stealth, "the search has not finished yet");
    play(&mut state, Action::ChooseFoundCard { card: None });
    assert!(!state.has_pending_response());
    assert!(!unit(&state, id).stealth);
}

// Codex, Stealth and Infiltrate FAQ. A special ability still interacts
// when its source has no tap cost. The thrown ally is only a passenger.
#[test]
fn a_throw_without_a_tap_cost_ends_infiltrate_only_on_the_actor() {
    let mut state = realm();
    let giant = veteran(&mut state, "Siege Giant", 1, 7);
    let ally = veteran(&mut state, "Foot Soldier", 0, 7);
    unit_mut(&mut state, ally).stealth = true;
    cast(&mut state, "Infiltrate", None, Some(giant));
    assert_eq!(unit(&state, giant).controller, 0);
    assert!(unit(&state, giant).stealth);
    play(
        &mut state,
        Action::ActivateAbility {
            source_id: giant,
            ability: Activation::ThrowUnit {
                unit_id: ally,
                sq: 13,
            },
        },
    );
    assert_eq!(unit(&state, ally).sq, 13);
    assert!(unit(&state, ally).stealth);
    assert!(!unit(&state, giant).stealth);
    assert_eq!(unit(&state, giant).controller, 1);
}

#[test]
fn casting_waits_for_the_spells_deathrite_before_breaking_stealth() {
    let mut state = realm();
    let id = veteran(&mut state, "Apprentice Wizard", 0, 7);
    let martyrs = veteran(&mut state, "Martyrs of Tomorrow", 0, 7);
    let ally = veteran(&mut state, "Bosk Troll", 0, 7);
    unit_mut(&mut state, id).stealth = true;
    state.players[0].hand.push(card("Feign Death"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: id,
            target_sq: None,
            target_unit: Some(martyrs),
        },
    );
    let ward = Action::ChooseWard {
        bearer: Some(WardBearer::Unit(ally)),
    };
    assert!(state.actions(Player::P0).contains(&ward));
    assert!(
        unit(&state, id).stealth,
        "the Deathrite is still on the Storyline"
    );
    play(&mut state, ward);
    assert!(unit(&state, ally).ward);
    assert!(!state.has_pending_response());
    assert!(!unit(&state, id).stealth);
}

// A hit interacts even when the only damage is prevented. An activation
// involving damage interacts before the victim's Deathrite can resolve.
#[test]
fn triggered_damage_even_when_prevented_breaks_stealth_but_a_miss_does_not() {
    for hit in [false, true] {
        let mut state = realm();
        let id = veteran(&mut state, "Colicky Dragonettes", 0, 7);
        unit_mut(&mut state, id).stealth = true;
        let target = veteran(&mut state, "Bosk Troll", 1, 8);
        veteran(&mut state, "Shield Maidens", 1, 13);
        play(&mut state, Action::EndTurn);
        let direction = if hit {
            CardinalDirection::East
        } else {
            CardinalDirection::West
        };
        play(&mut state, Action::ChooseDirection { direction });
        assert_eq!(unit(&state, target).damage, 0);
        assert_eq!(unit(&state, id).stealth, !hit);
    }
}

#[test]
fn a_damaging_ability_breaks_stealth_before_its_victims_deathrite() {
    let mut state = realm();
    let id = veteran(&mut state, "Midland Army", 0, 7);
    unit_mut(&mut state, id).stealth = true;
    veteran(&mut state, "Martyrs of Tomorrow", 1, 8);
    let ally = veteran(&mut state, "Bosk Troll", 1, 10);
    veteran(&mut state, "Bosk Troll", 1, 11);
    play(
        &mut state,
        Action::ActivateAbility {
            source_id: id,
            ability: Activation::Printed {
                slot: 0,
                target_sq: Some(8),
                target_unit: None,
            },
        },
    );
    let ward = Action::ChooseWard {
        bearer: Some(WardBearer::Unit(ally)),
    };
    assert!(state.actions(Player::P1).contains(&ward));
    assert!(!unit(&state, id).stealth);
    play(&mut state, ward);
    assert!(unit(&state, ally).ward);
}

#[test]
fn even_a_zero_power_strike_breaks_stealth() {
    let mut state = realm();
    let id = veteran(&mut state, "Grandmaster Wizard", 0, 7);
    unit_mut(&mut state, id).stealth = true;
    let target = veteran(&mut state, "Foot Soldier", 1, 7);
    assert_eq!(state.unit_attack(unit(&state, id)), 0);
    strike_unit(&mut state, id, target);
    assert_eq!(unit(&state, target).damage, 0);
    assert!(!unit(&state, id).stealth);
}

// Codex, Ward. Attacking is a basic ability. Only the damage can consume
// Ward. Prevented damage gives the vampire no healing.
#[test]
fn an_attack_reaches_a_warded_apprentice_but_the_vampire_only_heals_unprevented_damage() {
    for ward in [false, true] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        let attacker_id = veteran(&mut state, "Daperyll Vampire", 0, 7);
        let target_id = veteran(&mut state, "Apprentice Wizard", 1, 7);
        unit_mut(&mut state, attacker_id).stealth = true;
        unit_mut(&mut state, target_id).ward = ward;
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert!(!unit(&state, attacker_id).stealth);
        assert_eq!(state.unit_index(target_id).is_some(), ward);
        if ward {
            let wizard = unit(&state, target_id);
            assert_eq!((wizard.ward, wizard.damage), (false, 0));
        }
        assert_eq!(state.avatar_of(0).unwrap().life, if ward { 10 } else { 14 });
    }
}

#[test]
fn fight_and_activated_damage_hold_stealth_until_prevention_resolves() {
    use sorcery_engine::engine::{DamagePrevention, PreventionKind};
    for fight in [false, true] {
        let mut state = realm();
        let attacker_id = if fight {
            veteran(&mut state, "Daperyll Vampire", 0, 7)
        } else {
            veteran(&mut state, "Midland Army", 0, 7)
        };
        let target_id = veteran(&mut state, "Tufted Turtles", 1, if fight { 7 } else { 8 });
        unit_mut(&mut state, attacker_id).stealth = true;
        unit_mut(&mut state, target_id).ward = true;
        let action = if fight {
            Action::AttackUnit {
                attacker_id,
                target_id,
            }
        } else {
            Action::ActivateAbility {
                source_id: attacker_id,
                ability: Activation::Printed {
                    slot: 0,
                    target_sq: Some(8),
                    target_unit: None,
                },
            }
        };
        play(&mut state, action);
        assert!(unit(&state, attacker_id).stealth);
        for effect in [
            DamagePrevention::Ward,
            DamagePrevention::Spend(PreventionKind::Printed),
        ] {
            let mut branch = state.clone();
            play(
                &mut branch,
                Action::ChooseDamagePrevention {
                    unit_id: target_id,
                    effect,
                },
            );
            assert_eq!(unit(&branch, target_id).damage, 0);
            assert_eq!(
                unit(&branch, target_id).ward,
                effect != DamagePrevention::Ward
            );
            assert!(!unit(&branch, attacker_id).stealth);
            assert!(!branch.has_pending_response());
        }
    }
}

#[test]
fn strike_healing_and_stealth_loss_precede_the_victims_deathrite() {
    let mut state = realm();
    avatar_mut(&mut state, 0).life = 10;
    let attacker_id = veteran(&mut state, "Daperyll Vampire", 0, 7);
    unit_mut(&mut state, attacker_id).stealth = true;
    let target_id = veteran(&mut state, "Martyrs of Tomorrow", 1, 7);
    let ally = veteran(&mut state, "Bosk Troll", 1, 10);
    veteran(&mut state, "Bosk Troll", 1, 11);
    play(
        &mut state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    let ward = Action::ChooseWard {
        bearer: Some(WardBearer::Unit(ally)),
    };
    assert!(state.actions(Player::P1).contains(&ward));
    assert_eq!(state.avatar_of(0).unwrap().life, 14);
    assert!(!unit(&state, attacker_id).stealth);
    play(&mut state, ward);
    assert!(unit(&state, ally).ward);
}
