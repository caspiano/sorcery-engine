//! Publisher errata in the Updated Cards entry.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, CardinalDirection, DamageOrigin};

#[test]
fn striking_a_site_cannot_consume_lance_or_trigger_unit_damage_bonuses_and_healing() {
    for (name, power, item) in [
        ("Blood Ravens", 1, None),
        ("Daperyll Vampire", 4, None),
        ("Sir Galahad", 3, None),
        ("Bosk Troll", 3, Some("Lance")),
        ("Bosk Troll", 3, Some("Mask of Mayhem")),
        ("Bosk Troll", 3, Some("Grim Guisarme")),
    ] {
        let mut state = realm();
        site(&mut state, "Valley", 1, 7);
        avatar_mut(&mut state, 0).life = 10;
        let attacker_id = veteran(&mut state, name, 0, 7);
        if let Some(item) = item {
            let carried = (item != "Mask of Mayhem").then_some(attacker_id);
            conjure_artifact_for(&mut state, item, 0, 7, Region::Surface, carried);
        }
        play(&mut state, Action::AttackSite { attacker_id, sq: 7 });
        assert!(!state.has_pending_response());
        assert_eq!(
            state.avatar_of(1).unwrap().life,
            20 - power,
            "{name} {item:?}"
        );
        assert_eq!(state.avatar_of(0).unwrap().life, 10, "{name}");
        if item == Some("Lance") {
            assert!(
                state
                    .artifacts
                    .iter()
                    .any(|a| a.card == card("Lance") && a.carried_by == Some(attacker_id))
            );
        }
    }
}

#[test]
fn seirawan_hydra_heals_a_single_trolls_strike_but_dies_to_simultaneous_strikes() {
    for count in 1..=2 {
        let mut state = realm();
        site(&mut state, "Valley", 1, 7);
        let attacker_id = veteran(&mut state, "Seirawan Hydra", 0, 7);
        let mut units = 0;
        let guards: Vec<_> = (0..count)
            .map(|_| {
                let id = veteran(&mut state, "Bosk Troll", 1, 7);
                units |= 1 << state.unit_index(id).unwrap();
                id
            })
            .collect();
        play(&mut state, Action::AttackSite { attacker_id, sq: 7 });
        play(&mut state, Action::Defend { units });
        if count == 2 {
            play(
                &mut state,
                Action::AllocateDamage {
                    target_id: guards[0],
                    amount: 3,
                },
            );
            assert!(state.unit_index(attacker_id).is_none());
        } else {
            assert_eq!(unit(&state, attacker_id).damage, 0);
        }
        assert!(guards.iter().all(|&id| state.unit_index(id).is_none()));
    }
}

#[test]
fn piercing_projectiles_spare_the_caster_and_hit_only_one_unit_per_location() {
    for name in ["Heat Ray", "Ice Lance", "Rhongomyniad"] {
        let mut state = realm();
        let caster = state.players[0].avatar_unit_id;
        let [first, second] = [0, 1].map(|_| veteran(&mut state, "Brown Bears", 1, 3));
        let direction = CardinalDirection::East;
        if name == "Rhongomyniad" {
            conjure_artifact_for(&mut state, name, 0, 2, Region::Surface, Some(caster));
            let source_id = state.artifacts[0].id;
            play(
                &mut state,
                Action::ActivateAbility {
                    source_id,
                    ability: Activation::Aim(direction),
                },
            );
        } else {
            cast(&mut state, name, None, None);
            play(&mut state, Action::ChooseDirection { direction });
        }
        play(&mut state, Action::ChooseProjectileHit { unit_id: second });
        if name == "Ice Lance" {
            play(
                &mut state,
                Action::ChooseDamage {
                    origin: DamageOrigin::Projectile,
                    deal: true,
                },
            );
        }
        assert_eq!(state.avatar_of(0).unwrap().life, 20);
        assert_eq!(unit(&state, first).damage, 0);
        assert_eq!(
            unit(&state, second).damage,
            if name == "Rhongomyniad" { 3 } else { 2 }
        );
    }
}

// Codex, When It Arrives. Sharing the starting location is sufficient.
// A target blocked during its drag never reaches Pudge.
#[test]
fn pudge_can_only_fight_a_unit_that_shares_its_location_after_the_drag() {
    for (sq, blocked) in [(5, false), (7, false), (7, true)] {
        let mut state = realm();
        let source_id = veteran(&mut state, "Pudge Butcher", 0, 5);
        let target_id = veteran(&mut state, "Brown Bears", 1, sq);
        if blocked {
            site(&mut state, "Gnome Hollows", 0, 6);
        }
        play(
            &mut state,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchProjectile,
            },
        );
        play(
            &mut state,
            Action::ChooseDirection {
                direction: CardinalDirection::East,
            },
        );
        let fight = Action::ChooseTarget {
            target_id: Some(target_id),
        };
        assert_eq!(unit(&state, target_id).sq, if blocked { sq } else { 5 });
        assert_eq!(
            state.actions(Player::P0).contains(&fight),
            !blocked,
            "{sq} {blocked}"
        );
        assert_eq!(state.apply(Player::P0, fight).is_ok(), !blocked);
    }
}

// Publisher FAQ, Squirming Mass. It cannot rescue itself by gaining
// power from the unit it killed in the same exchange.
#[test]
fn squirming_mass_cannot_survive_a_simultaneous_death_by_gaining_power() {
    let mut state = realm();
    let attacker_id = veteran(&mut state, "Squirming Mass", 0, 7);
    unit_mut(&mut state, attacker_id).power_mod = 1;
    let target_id = veteran(&mut state, "Foot Soldier", 1, 7);
    play(
        &mut state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    assert!(state.unit_index(target_id).is_none());
    assert!(state.unit_index(attacker_id).is_none());
}

#[test]
fn an_uncontrolled_trinket_returns_to_its_owner_after_either_turn() {
    for owner in 0..2 {
        let mut state = realm();
        let name = "Torshammar Trinket";
        conjure_artifact_for(&mut state, name, owner, 7, Region::Surface, None);
        play(&mut state, Action::EndTurn);
        assert!(state.artifacts.is_empty());
        assert!(state.players[usize::from(owner)].hand.contains(&card(name)));
        assert!(
            !state.players[usize::from(1 - owner)]
                .hand
                .contains(&card(name))
        );
    }
}

#[test]
fn gargoyle_remains_controlled_in_monument_form() {
    use sorcery_engine::ecs::world::EntityId;
    let mut state = realm();
    let id = veteran(&mut state, "Monastery Gargoyle", 0, 7);
    let key = EntityId::try_from(id).unwrap();
    play(&mut state, Action::EndTurn);
    play(&mut state, Action::ChooseEntity { entity_id: None });
    assert_eq!(state.realm.controller(key), Some(0));
    assert_eq!(state.realm.entity(key).unwrap().owner(), 0);
}
