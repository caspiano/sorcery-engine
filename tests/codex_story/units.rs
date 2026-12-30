use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::deal_damage_to_unit_id;
use sorcery_engine::engine::{check_state_based, strike_unit};

// Codex, Split Power. Distinguish the three reads of the same unit with
// unequal stats. In particular, 3/2 strikes for 3 but enters Gnome Hollows.
#[test]
fn strike_lethal_total_and_entry_restriction_read_the_correct_side_of_split_power() {
    for (name, attack, defence) in [("White Knight", 3, 5), ("Brother Knight", 3, 2)] {
        let mut state = realm();
        let id = veteran(&mut state, name, 0, 7);
        let knight = unit(&state, id);
        assert_eq!(state.unit_attack(knight), attack);
        assert_eq!(state.unit_defence(knight), defence);
        let power = (attack + defence) / 2;
        assert_eq!(state.unit_power(knight), power);
        site(&mut state, "Gnome Hollows", 0, 8);
        assert_eq!(state.actions(0).contains(&step(id, 8)), power < 3);
        assert_eq!(state.clone().apply(0, step(id, 8)).is_ok(), power < 3);
        let victim = veteran(&mut state, "Brown Bears", 1, 7);
        strike_unit(&mut state, id, victim);
        assert_eq!(unit(&state, victim).damage, attack);
        for amount in 0..=defence + 1 {
            let mut branch = state.clone();
            deal_damage_to_unit_id(&mut branch, id, amount);
            check_state_based(&mut branch);
            assert_eq!(
                branch.unit_index(id).is_none(),
                amount >= defence,
                "{name} took {amount}"
            );
        }
    }
}

// Codex, Silenced. Test every combination of existing marks independently of
// granted abilities. Silence removes printed spellcasting and leaves movement.
#[test]
fn silence_preserves_existing_marks_and_granted_abilities_but_removes_spellcasting() {
    for stealth in [false, true] {
        for ward in [false, true] {
            let mut state = realm();
            let id = veteran(&mut state, "Apprentice Wizard", 0, 7);
            cast(&mut state, "Charge", Some(7), Some(id));
            cast(&mut state, "Power of Flight", None, Some(id));
            unit_mut(&mut state, id).stealth = stealth;
            unit_mut(&mut state, id).ward = ward;
            let summon = Action::CastMinionWithCaster {
                hand_idx: 0,
                caster_id: id,
                sq: 7,
                region: Region::Surface,
            };
            assert!(state.actions(0).contains(&summon));
            veteran(&mut state, "Sisters of Silence", 1, 6);
            check_state_based(&mut state);
            let wizard = unit(&state, id);
            assert!(wizard.silenced);
            assert_eq!((wizard.stealth, wizard.ward), (stealth, ward));
            let keywords = state.unit_keywords(wizard);
            assert!(!keywords.has(Keywords::SPELLCASTER));
            assert!(keywords.has(Keywords::AIRBORNE));
            assert!(keywords.has(Keywords::CHARGE));
            assert_eq!(
                (state.unit_attack(wizard), state.unit_defence(wizard)),
                (1, 1)
            );
            let offers = state.actions(0);
            assert!(offers.contains(&step(id, 13)));
            assert!(!offers.contains(&summon));
            assert!(state.apply(0, summon).is_err());
        }
    }
}

// Codex, Spellcaster and Silenced. Each Spellcaster ability grants its
// own permission. The prohibition on a silenced caster still wins.
#[test]
fn granted_spellcasting_is_independent_of_a_restricted_printed_spellcaster() {
    use sorcery_engine::effects::conjure_artifact_for;
    for caster in ["Lava Salamander", "Wind Sylph", "Bosk Troll"] {
        for grant in [
            None,
            Some("Hand of Glory"),
            Some("Merlin's Staff"),
            Some("Standing Stones"),
        ] {
            let mut base = realm();
            let caster_id = veteran(&mut base, caster, 0, 7);
            match grant {
                Some("Standing Stones") => site(&mut base, "Standing Stones", 0, 7),
                Some(name) => {
                    conjure_artifact_for(&mut base, name, 0, 7, Region::Surface, Some(caster_id))
                }
                None => {}
            }
            for silence in [false, true] {
                let mut branch = base.clone();
                if silence {
                    veteran(&mut branch, "Sisters of Silence", 1, 6);
                }
                check_state_based(&mut branch);
                let actor = unit(&branch, caster_id);
                assert_eq!(actor.silenced, silence);
                if grant.is_some() {
                    assert!(branch.unit_keywords(actor).has(Keywords::SPELLCASTER));
                }
                for spell in ["Wild Fanatic", "Cloud Spirit", "Bosk Troll"] {
                    let mut state = branch.clone();
                    state.players[0].hand.push(card(spell));
                    let printed = matches!(
                        (caster, spell),
                        ("Lava Salamander", "Wild Fanatic") | ("Wind Sylph", "Cloud Spirit")
                    );
                    let granted = match grant {
                        None => false,
                        Some("Hand of Glory") => spell == "Wild Fanatic",
                        _ => true,
                    };
                    let permitted = (printed || granted) && !silence;
                    let cast = Action::CastMinionWithCaster {
                        hand_idx: 0,
                        caster_id,
                        sq: 12,
                        region: Region::Surface,
                    };
                    let mana = state.available_mana(0);
                    let label = format!("{caster}, {grant:?}, {spell}, silenced={silence}");
                    assert_eq!(
                        state.actions(0).contains(&cast),
                        permitted,
                        "offer, {label}"
                    );
                    assert_eq!(state.apply(0, cast).is_ok(), permitted, "apply, {label}");
                    assert_eq!(state.players[0].hand.is_empty(), permitted);
                    assert_eq!(state.available_mana(0) < mana, permitted);
                }
            }
        }
    }
}

#[test]
fn silence_removes_pudges_printed_immobility_but_keeps_entangle_terrain() {
    for entangled in [false, true] {
        let mut state = realm();
        let id = veteran(&mut state, "Pudge Butcher", 0, 7);
        if entangled {
            state.players[0].hand.push(card("Entangle Terrain"));
            play(
                &mut state,
                Action::CastAura {
                    hand_idx: 0,
                    anchor_sq: 6,
                },
            );
        }
        assert!(!state.actions(0).contains(&step(id, 8)));
        veteran(&mut state, "Sisters of Silence", 1, 6);
        check_state_based(&mut state);
        assert!(unit(&state, id).silenced);
        assert_eq!(
            state
                .unit_keywords(unit(&state, id))
                .has(Keywords::IMMOBILE),
            entangled
        );
        assert_eq!(state.actions(0).contains(&step(id, 8)), !entangled);
        assert_eq!(state.apply(0, step(id, 8)).is_ok(), !entangled);
    }
}

// Codex, Strikes vs. Multiple Units. The victim stays in the fight with
// one defender. Both strike the attacker simultaneously.
fn two_defenders(state: &mut GameState, attacker_id: u16, target_id: u16, guard: u16) {
    play(
        state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    let units = 1 << state.unit_index(guard).unwrap();
    play(state, Action::Defend { units });
    play(state, Action::StayInFight { stay: true });
    assert_eq!(state.action_player(), 0);
}

#[test]
fn a_single_strike_can_split_every_way_and_one_ward_prevents_both_return_strikes() {
    for power in 1i16..=8 {
        let mut state = realm();
        let attacker = veteran(&mut state, "Bosk Troll", 0, 7);
        unit_mut(&mut state, attacker).power_mod = (power - 3) as i8;
        unit_mut(&mut state, attacker).ward = true;
        let [target, guard] = [0, 1].map(|_| {
            let id = veteran(&mut state, "Brown Bears", 1, 7);
            unit_mut(&mut state, id).power_mod = 10;
            id
        });
        two_defenders(&mut state, attacker, target, guard);
        let offers = state.actions(0);
        for amount in -1..=power + 1 {
            let mut branch = state.clone();
            // Giving the entire strike to the guard is how zero is assigned.
            let split = if amount == 0 {
                Action::AllocateDamage {
                    target_id: guard,
                    amount: power,
                }
            } else {
                Action::AllocateDamage {
                    target_id: target,
                    amount,
                }
            };
            let legal = (0..=power).contains(&amount);
            assert_eq!(offers.contains(&split), legal, "{amount} of {power}");
            assert_eq!(branch.apply(0, split).is_ok(), legal);
            if legal {
                let damage = [target, guard].map(|id| unit(&branch, id).damage);
                assert_eq!(damage, [amount, power - amount]);
                let attacker = unit(&branch, attacker);
                assert_eq!((attacker.ward, attacker.damage), (false, 0));
            }
        }
    }
}

#[test]
fn phantasmal_shade_is_struck_even_when_assigned_no_damage() {
    let mut state = realm();
    let attacker = veteran(&mut state, "Bosk Troll", 0, 7);
    let target = veteran(&mut state, "Brown Bears", 1, 7);
    let shade = veteran(&mut state, "Phantasmal Shade", 1, 7);
    two_defenders(&mut state, attacker, target, shade);
    play(
        &mut state,
        Action::AllocateDamage {
            target_id: target,
            amount: 3,
        },
    );
    assert_eq!(unit(&state, target).damage, 3);
    assert!(state.unit_index(shade).is_none(), "struck for zero");
}

#[test]
fn only_strictly_weaker_allies_can_be_carried_using_average_split_power() {
    for delta in -2..=3 {
        let mut state = realm();
        let unit_id = veteran(&mut state, "Haast Eagle", 0, 7);
        let knight = veteran(&mut state, "Brother Knight", 0, 7);
        unit_mut(&mut state, knight).power_mod = delta;
        let action = Action::PickUpCargo {
            unit_id,
            units: 1 << state.unit_index(knight).unwrap(),
            artifacts: 0,
        };
        let weaker = (3 + 2) / 2 + delta < 3;
        assert_eq!(state.actions(0).contains(&action), weaker);
        assert_eq!(state.apply(0, action).is_ok(), weaker);
    }
}

// Codex, Zero. No positive damage means no damage event or Ward loss.
// Phantasmal Shade still reacts to a zero-power strike.
#[test]
fn zero_power_is_nonlethal_until_positive_damage_and_zero_damage_preserves_ward() {
    for amount in [0, 1] {
        let mut state = realm();
        let id = veteran(&mut state, "Grandmaster Wizard", 0, 7);
        let protected = veteran(&mut state, "Holy Warrior", 1, 7);
        check_state_based(&mut state);
        assert_eq!(state.unit_power(unit(&state, id)), 0);
        assert!(unit(&state, protected).ward);
        deal_damage_to_unit_id(&mut state, protected, amount);
        deal_damage_to_unit_id(&mut state, id, amount);
        check_state_based(&mut state);
        assert_eq!(unit(&state, protected).ward, amount == 0);
        assert_eq!(state.unit_index(id).is_some(), amount == 0);
        if amount == 0 {
            let shade = veteran(&mut state, "Phantasmal Shade", 1, 7);
            strike_unit(&mut state, id, shade);
            check_state_based(&mut state);
            assert!(state.unit_index(shade).is_none());
        }
    }
}

// Codex, Wounded. A changed maximum replaces the printed life total.
// Minions compare damage marks even if their life field is different.
#[test]
fn wounds_use_current_maximum_life_only_for_avatars() {
    use sorcery_engine::catalog::minion_conditions::set_avatar_max_life;
    let mut state = realm();
    for owner in [0, 1] {
        let avatar = state.players[usize::from(owner)].avatar_unit_id;
        let troll = veteran(&mut state, "Bosk Troll", owner, 6);
        for maximum in [1, 7, 20, 24] {
            set_avatar_max_life(&mut state, owner, maximum);
            for life in 0..=maximum {
                for damage in [0, 1, 2] {
                    for id in [avatar, troll] {
                        let u = unit_mut(&mut state, id);
                        u.life = life;
                        u.damage = damage;
                        let wounded = if id == avatar { life < maximum } else { damage > 0 };
                        assert_eq!(u.is_wounded(), wounded);
                    }
                }
            }
        }
    }
}
