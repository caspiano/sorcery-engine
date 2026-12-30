//! Codex Kill Credit, examples in priority order. Observe each candidate separately
//! through Crown of the Victor after resolution so its bonus cannot affect the kill.
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, LaunchCost};
use sorcery_engine::grid::CardinalDirection;

#[track_caller]
fn credit(state: &GameState, id: u16, earned: bool) {
    let mut probe = state.clone();
    let u = get(state, id);
    conjure_artifact_for(
        &mut probe,
        "Crown of the Victor",
        u.controller,
        u.sq,
        u.region,
        Some(id),
    );
    assert_eq!(
        probe.unit_attack(get(&probe, id)) - state.unit_attack(u),
        if earned { 3 } else { 0 },
        "kill credit for unit {id}"
    );
}

#[test]
fn vile_imp_only_earns_credit_for_lethal_genesis_damage() {
    for (victim, dies) in [
        ("Foot Soldier", true),
        ("Field Laborers", true),
        ("Bosk Troll", false),
    ] {
        let mut state = realm(0);
        state.sites[6] = Some(Site::played(card("Wasteland"), 0, 6));
        state.players[0].hand.push(card("Vile Imp"));
        state.gain_mana(0, 2);
        let target = minion(&mut state, victim, 1, 7);
        act(
            &mut state,
            0,
            Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Surface,
            },
        );
        let imp = state
            .units
            .iter()
            .find(|u| u.card == card("Vile Imp"))
            .unwrap()
            .id;
        act(
            &mut state,
            0,
            Action::ChooseEntity {
                entity_id: Some(target),
            },
        );
        assert_eq!(state.unit_index(target).is_none(), dies, "{victim}");
        credit(&state, imp, dies);
        credit(&state, state.players[0].avatar_unit_id, false);
    }
}

fn cast(state: &mut GameState, name: &str, target: Option<u16>) -> u16 {
    state.players[0].hand.push(card(name));
    state.gain_mana(0, 3);
    let caster_id = state.players[0].avatar_unit_id;
    let spell = choices(state, 0)
        .into_iter()
        .find(|a| {
            matches!(a,
                Action::CastMagic{caster_id:id,target_unit:u,..} if *id==caster_id && *u==target
            )
        })
        .unwrap_or_else(|| panic!("cannot cast {name} on {target:?}"));
    act(state, 0, spell);
    caster_id
}

#[test]
fn bury_credits_the_caster_for_forced_underground_death() {
    for (victim, dies) in [("Bosk Troll", true), ("Sand Worm", false)] {
        let mut state = realm(0);
        let target = minion(&mut state, victim, 1, 7);
        let caster = cast(&mut state, "Bury", Some(target));
        assert_eq!(state.unit_index(target).is_none(), dies);
        if !dies {
            assert_eq!(get(&state, target).region, Region::Underground);
        }
        credit(&state, caster, dies);
    }
}

#[test]
fn asmodeus_earns_credit_on_activation_even_for_friendly_destruction() {
    for player in 0..=1 {
        let mut state = realm(0);
        let source_id = minion(&mut state, "Asmodeus", 0, 6);
        let victim = minion(&mut state, "Field Laborers", player, 6);
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::BreakStealth,
            },
        );
        assert!(state.unit_index(victim).is_none());
        assert!(
            state.players[player as usize]
                .cemetery
                .contains(&card("Field Laborers"))
        );
        credit(&state, source_id, true);
        credit(&state, state.players[0].avatar_unit_id, false);
    }
}

#[test]
fn both_trebuchet_activators_share_credit_and_bystanders_do_not() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let mut pair = [
            minion(&mut state, "Foot Soldier", 0, 2),
            minion(&mut state, "Foot Soldier", 0, 2),
        ];
        if reverse {
            pair.reverse();
        }
        let [bearer, helper_id] = pair;
        let idle = minion(&mut state, "Foot Soldier", 0, 2);
        conjure_artifact_for(
            &mut state,
            "Payload Trebuchet",
            0,
            2,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts.last().unwrap().id;
        state.players[0].hand.push(card("Arc Lightning"));
        let victim = minion(&mut state, "Foot Soldier", 1, 5);
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchAt {
                    helper_id,
                    sq: 5,
                    cost: LaunchCost::Discard,
                    index: 0,
                },
            },
        );
        assert!(state.unit_index(victim).is_none());
        for id in pair {
            assert!(get(&state, id).tapped);
            credit(&state, id, true);
        }
        credit(&state, idle, false);
    }
}

#[test]
fn a_catapult_keeps_both_activators_across_redirects_and_awards_only_a_real_kill() {
    use sorcery_engine::engine::DamageRedirect;
    for (payload, ward, dies) in [
        ("Foot Soldier", false, false),
        ("Amazon Warriors", false, true),
        ("Amazon Warriors", true, false),
    ] {
        let mut state = realm(0);
        let bearer = minion(&mut state, "Pit Vipers", 0, 2);
        let helper_id = minion(&mut state, "Foot Soldier", 0, 2);
        conjure_artifact_for(
            &mut state,
            "Corpse Catapult",
            0,
            2,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts.last().unwrap().id;
        state.players[0].cemetery.push(card(payload));
        let avatar = state.players[1].avatar_unit_id;
        get_mut(&mut state, avatar).sq = 5;
        let guards = [0, 1].map(|_| minion(&mut state, "Bruin", 1, 6));
        for guard in guards {
            get_mut(&mut state, guard).ward = ward;
        }
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchAt {
                    helper_id,
                    sq: 5,
                    cost: LaunchCost::Banish { owner: 0 },
                    index: 0,
                },
            },
        );
        for id in [bearer, helper_id] {
            assert!(get(&state, id).tapped);
            credit(&state, id, false);
        }
        for unit_id in guards {
            let mut branch = state.clone();
            act(
                &mut branch,
                1,
                Action::ChooseDamageRedirect {
                    from: avatar,
                    choice: Some(DamageRedirect::Printed { unit_id }),
                },
            );
            assert_eq!(branch.unit_index(unit_id).is_none(), dies);
            assert_eq!(get(&branch, avatar).life, 20);
            for id in [bearer, helper_id] {
                credit(&branch, id, dies);
            }
        }
    }
}

#[test]
fn grapple_shot_prioritises_the_striker_over_the_spellcaster() {
    for (start, end, direction) in [
        (10, 14, CardinalDirection::East),
        (14, 10, CardinalDirection::West),
    ] {
        let mut state = realm(0);
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        let striker = minion(&mut state, "Ten-tonne Slug", 0, start);
        let victim = minion(&mut state, "Foot Soldier", 1, end);
        let caster = cast(&mut state, "Grapple Shot", None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: striker });
        act(&mut state, 0, Action::ChooseDirection { direction });
        act(
            &mut state,
            0,
            Action::ChooseTarget {
                target_id: Some(victim),
            },
        );
        assert_eq!(get(&state, striker).sq, end);
        assert!(state.unit_index(victim).is_none());
        credit(&state, striker, true);
        credit(&state, caster, false);
    }
}

#[test]
fn losing_a_passive_defence_bonus_never_credits_the_source() {
    for player in 0..=1 {
        let mut state = realm(0);
        let mayor = minion(&mut state, "Mayor of Milborne", 0, 6);
        let victim = minion(&mut state, "Field Laborers", player, 12);
        get_mut(&mut state, victim).damage = 2;
        settle(&mut state);
        assert_eq!(state.unit_defence(get(&state, victim)), 3);
        act(
            &mut state,
            0,
            Action::MoveUnit {
                unit_id: mayor,
                dest: surface(1),
            },
        );
        assert!(state.unit_index(victim).is_none());
        credit(&state, mayor, false);
    }
}

#[test]
fn a_marked_changeling_returned_to_hand_still_earns_the_killer_credit() {
    for owner in 0..=1 {
        let mut state = realm(0);
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        state.sites[7] = Some(Site::played(card("The Geistwood"), 0, 7));
        let id = minion(&mut state, "Fey Changeling", owner, 7);
        minion(&mut state, "Foot Soldier", owner, 7);
        let caster = cast(&mut state, "Zap!", Some(id));
        act(
            &mut state,
            owner,
            Action::ChooseGenesisTarget {
                id: Some(id),
                at: None,
            },
        );
        assert!(state.unit_index(id).is_none());
        assert!(
            state.players[owner as usize]
                .hand
                .contains(&card("Fey Changeling"))
        );
        assert!(
            !state.players[owner as usize]
                .cemetery
                .contains(&card("Fey Changeling"))
        );
        credit(&state, caster, true);
    }
}

// Codex, Kill Credit and Flaming Sword FAQ. The weapon deals the damage,
// but its bearer gets the kill. A later Crown must see it even when the
// bearer did not already have an ability that triggers on an attack kill.
#[test]
fn sword_kills_count_for_the_bearer_without_an_attack_trigger() {
    for seat in [0, 1] {
        for route in ["attack", "ranged", "ability", "strike"] {
            let mut s = realm(seat);
            let name = match route {
                "ability" => "Gloam Toads",
                "ranged" => "Kite Archer",
                _ => "Foot Soldier",
            };
            let attacker_id = minion(&mut s, name, seat, 6);
            conjure_artifact_for(
                &mut s,
                "Flaming Sword",
                seat,
                6,
                Region::Surface,
                Some(attacker_id),
            );
            let square = if matches!(route, "ability" | "ranged") {
                7
            } else {
                6
            };
            let target_id = minion(&mut s, "Ten-tonne Slug", 1 - seat, square);
            get_mut(&mut s, target_id).power_mod = 2;
            get_mut(&mut s, target_id).disabled = true;
            // The Toads pull their target here before striking.
            let impact = if route == "ability" { 6 } else { square };
            let victim = minion(&mut s, "Foot Soldier", 1 - seat, impact);
            get_mut(&mut s, victim).tapped = true;
            match route {
                "attack" => act(
                    &mut s,
                    seat,
                    Action::AttackUnit {
                        attacker_id,
                        target_id,
                    },
                ),
                "ranged" => {
                    act(
                        &mut s,
                        seat,
                        Action::ShootRanged {
                            unit_id: attacker_id,
                            direction: CardinalDirection::East,
                        },
                    );
                    act(
                        &mut s,
                        seat,
                        Action::ChooseProjectileHit { unit_id: target_id },
                    );
                    act(&mut s, seat, Action::ChooseStep { dest: None });
                }
                "ability" => act(
                    &mut s,
                    seat,
                    Action::ActivateAbility {
                        source_id: attacker_id,
                        ability: Activation::Printed {
                            slot: 0,
                            target_unit: Some(target_id),
                            target_sq: Some(6),
                        },
                    },
                ),
                _ => {
                    sorcery_engine::engine::strike_unit(&mut s, attacker_id, target_id);
                    settle(&mut s);
                }
            }
            assert!(s.unit_index(victim).is_none(), "{route}");
            assert!(s.unit_index(target_id).is_some(), "{route}");
            credit(&s, attacker_id, true);
            credit(&s, target_id, false);
        }
    }
}

// A redirected splash on an attack can earn an optional draw. Its
// recipient is determined only after the guard makes the choice.
#[test]
fn battlemage_gets_one_draw_for_the_actual_redirected_sword_kill() {
    use sorcery_engine::engine::DamageRedirect;
    for seat in [0, 1] {
        let mut s = realm_with_avatar(seat, "Battlemage");
        let attacker_id = s.players[seat as usize].avatar_unit_id;
        let enemy = 1 - seat;
        let from = s.players[enemy as usize].avatar_unit_id;
        get_mut(&mut s, attacker_id).sq = 6;
        get_mut(&mut s, from).sq = 6;
        get_mut(&mut s, from).tapped = true;
        conjure_artifact_for(
            &mut s,
            "Flaming Sword",
            seat,
            6,
            Region::Surface,
            Some(attacker_id),
        );
        let target_id = minion(&mut s, "Ten-tonne Slug", enemy, 6);
        // No retaliatory damage on the attacking Avatar. Bodyguard could
        // intercept that damage as well, even for the opposing player.
        get_mut(&mut s, target_id).disabled = true;
        let guard = minion(&mut s, "Royal Bodyguard", enemy, 7);
        get_mut(&mut s, guard).tapped = true;
        act(
            &mut s,
            seat,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        for prevent in [false, true] {
            let mut b = s.clone();
            let choice = prevent.then_some(DamageRedirect::Printed { unit_id: guard });
            act(&mut b, enemy, Action::ChooseDamageRedirect { from, choice });
            if prevent {
                act(
                    &mut b,
                    seat,
                    Action::ChooseKillDraw {
                        source_id: attacker_id,
                        victim_id: guard,
                        draw: true,
                    },
                );
            }
            assert_eq!(b.unit_index(guard).is_none(), prevent);
            assert_eq!(b.players[seat as usize].hand.len(), usize::from(prevent));
            assert_eq!(get(&b, from).life, if prevent { 20 } else { 16 });
            assert!(!b.has_pending_response());
            credit(&b, attacker_id, prevent);
        }
    }
}

#[test]
fn two_swords_each_deal_one_batch_and_prevention_is_spent_only_once() {
    use sorcery_engine::engine::{DamagePrevention, PreventionKind};
    for seat in [0, 1] {
        let mut s = realm(seat);
        let attacker_id = minion(&mut s, "Foot Soldier", seat, 6);
        for _ in 0..2 {
            conjure_artifact_for(
                &mut s,
                "Flaming Sword",
                seat,
                6,
                Region::Surface,
                Some(attacker_id),
            );
        }
        let target_id = minion(&mut s, "Ten-tonne Slug", 1 - seat, 6);
        get_mut(&mut s, target_id).disabled = true;
        let witness = minion(&mut s, "Ten-tonne Slug", 1 - seat, 6);
        let unit_id = minion(&mut s, "Tufted Turtles", 1 - seat, 6);
        get_mut(&mut s, unit_id).ward = true;
        for id in [unit_id, witness] {
            get_mut(&mut s, id).tapped = true;
        }
        act(
            &mut s,
            seat,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        for effect in [
            DamagePrevention::Ward,
            DamagePrevention::Spend(PreventionKind::Printed),
        ] {
            let mut b = s.clone();
            act(
                &mut b,
                1 - seat,
                Action::ChooseDamagePrevention { unit_id, effect },
            );
            assert_eq!(get(&b, target_id).damage, 3);
            assert_eq!(get(&b, witness).damage, 6);
            assert_eq!(get(&b, unit_id).damage, 0);
            assert!(!get(&b, unit_id).ward);
            assert!(!b.has_pending_response());
        }
    }
}
