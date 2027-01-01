use sorcery_engine::engine::Picks;
use sorcery_engine::session::Player;
use super::*;

// Codex, Ownership and Control. The owner stays the same across pickup,
// changes of control and drop, including under King Arthur.
#[test]
fn carriable_artifacts_have_a_controller_exactly_while_carried() {
    // Ownership and dropping are unambiguous under King Arthur. The
    // card FAQ and Ownership and Control disagree while an item is held.
    for player in [0, 1] {
        for owner in [0, 1] {
            let mut s = realm();
            s.active_player = player;
            let bearer = put(&mut s, "Foot Soldier", player, surface(6));
            let id = artifact(&mut s, "Bull Whip", owner, surface(6), None);
            let item = id.try_into().unwrap();
            let control = |s: &GameState| {
                (
                    s.realm.entity(item).unwrap().owner(),
                    s.realm.controller(item),
                )
            };
            assert_eq!(control(&s), (owner, None));
            act(
                &mut s,
                player,
                Action::PickUp {
                    unit_id: bearer,
                    artifact_id: id,
                },
            );
            assert_eq!(control(&s), (owner, Some(player)));
            put(&mut s, "King Arthur", 1 - player, surface(18));
            settle(&mut s);
            assert_eq!(s.realm.entity(item).unwrap().owner(), owner);
            act(
                &mut s,
                player,
                Action::Drop {
                    unit_id: bearer,
                    artifact_id: id,
                },
            );
            assert_eq!(control(&s), (owner, None));
        }
    }
}

// Codex, Pick Up. A piece of equipment at the destination is available
// only when the Move and Attack sequence is over.
#[test]
fn pickup_is_unavailable_while_the_storyline_is_resolving() {
    let mut s = realm();
    let mover = put(&mut s, "Bosk Troll", 0, surface(6));
    put(&mut s, "Foot Soldier", 1, surface(7));
    let item = artifact(&mut s, "Bull Whip", 1, surface(7), None);
    let pickup = Action::PickUp {
        unit_id: mover,
        artifact_id: item,
    };
    assert!(!s.actions(Player::P0).contains(&pickup));
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: mover,
            dest: surface(7),
        },
    );
    assert!(s.has_pending_response());
    assert!(!s.actions(Player::P0).contains(&pickup));
    assert!(s.apply(Player::P0, pickup).is_err());
    act(
        &mut s,
        0,
        Action::ChooseMoveAttack {
            attacker_id: mover,
            target: None,
        },
    );
    assert!(!s.actions(Player::P1).contains(&pickup));
    act(&mut s, 1, Action::Intercept { unit_id: None });
    act(&mut s, 0, pickup);
    assert_eq!(s.artifacts[0].carried_by, Some(mover));
}

#[test]
fn killing_or_fatal_damage_resolves_deathrite_but_banishment_does_not() {
    use sorcery_engine::effects::{banish_minion, deal_damage_to_unit_id, kill_minion};
    for how in ["kill", "fatal", "banish"] {
        let mut s = realm();
        let tom = put(&mut s, "Sir Tom Thumb", 1, surface(7));
        unit_mut(&mut s, tom).controller = 0;
        match how {
            "kill" => kill_minion(&mut s, tom),
            "fatal" => deal_damage_to_unit_id(&mut s, tom, 3),
            _ => banish_minion(&mut s, tom, false),
        }
        settle(&mut s);
        assert!(s.unit_index(tom).is_none());
        let owner = &s.players[1];
        assert_eq!(owner.hand.contains(&card("Sir Tom Thumb")), how != "banish");
        assert_eq!(
            owner.banished.contains(&card("Sir Tom Thumb")),
            how == "banish"
        );
        assert!(owner.cemetery.is_empty());
        assert!(s.players[0].hand.is_empty());
    }
}

// Codex, Phrases with Subtle Meanings. An attack is restricted by Airborne
// and Stealth. A fight strikes both ways and an effect may grant one strike.
#[test]
fn pudge_can_fight_hippogriffs_even_though_he_cannot_attack_them() {
    use sorcery_engine::engine::CardinalDirection;
    let mut s = realm();
    let pudge = put(&mut s, "Pudge Butcher", 0, surface(6));
    let victim = put(&mut s, "Gyre Hippogriffs", 1, surface(6));
    assert!(!s.actions(Player::P0).contains(&Action::AttackUnit {
        attacker_id: pudge,
        target_id: victim
    }));
    unit_mut(&mut s, victim).sq = 8;
    let hook = s
        .actions(Player::P0)
        .into_iter()
        .find(|action| {
            matches!(action,
        Action::ActivateAbility {source_id,..} if *source_id == pudge)
        })
        .unwrap();
    act(&mut s, 0, hook);
    act(
        &mut s,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    );
    assert_eq!(unit(&s, victim).sq, 6);
    act(
        &mut s,
        0,
        Action::ChooseTarget {
            target_id: Some(victim),
        },
    );
    assert!(s.unit_index(victim).is_none());
    assert_eq!(unit(&s, pudge).damage, 3, "the Hippogriffs strike back");
}

#[test]
fn giant_shark_fights_stealthed_thieves_entering_water() {
    let mut s = realm();
    site(&mut s, 7, 0, "Pond");
    site(&mut s, 8, 0, "Pond");
    let shark = put(&mut s, "Giant Shark", 1, surface(8));
    let thieves = put(&mut s, "Band of Thieves", 0, surface(6));
    assert!(unit(&s, thieves).stealth);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: thieves,
            dest: surface(7),
        },
    );
    assert!(s.unit_index(thieves).is_none());
    assert_eq!(unit(&s, shark).damage, 3);
    assert_eq!(unit(&s, shark).sq, 7);
}

#[test]
fn grapple_shot_and_spin_attack_are_unanswered_strikes() {
    use sorcery_engine::engine::CardinalDirection;
    for (spell, at) in [("Grapple Shot", 8), ("Spin Attack", 6)] {
        let mut s = realm();
        let troll = put(&mut s, "Bosk Troll", 0, surface(6));
        let victim = put(&mut s, "Gyre Hippogriffs", 1, surface(at));
        if spell == "Grapple Shot" {
            grapple(&mut s, troll);
            act(
                &mut s,
                0,
                Action::ChooseDirection {
                    direction: CardinalDirection::East,
                },
            );
            act(
                &mut s,
                0,
                Action::ChooseTarget {
                    target_id: Some(victim),
                },
            );
        } else {
            cast_on(&mut s, spell, troll);
        }
        assert!(s.unit_index(victim).is_none());
        assert_eq!(unit(&s, troll).damage, 0);
        assert_eq!(unit(&s, troll).sq, at);
    }
}

#[test]
fn crave_golem_skips_stealth_and_airborne_and_the_victim_strikes_back() {
    for ignored in ["Gyre Hippogriffs", "Band of Thieves"] {
        let mut s = realm();
        let golem = put(&mut s, "Crave Golem", 0, surface(6));
        let hidden = put(&mut s, ignored, 1, surface(5));
        let mut alone = s.clone();
        act(&mut alone, 0, Action::EndTurn);
        assert_eq!(unit(&alone, golem).sq, 6);
        assert_eq!(unit(&alone, hidden).damage, 0);
        let prey = put(&mut s, "Foot Soldier", 1, surface(7));
        // The ineligible minion cannot volunteer to defend the attack.
        unit_mut(&mut s, hidden).tapped = true;
        act(&mut s, 0, Action::EndTurn);
        if s.actions(Player::P1).contains(&Action::Defend { units: Picks::NONE }) {
            act(&mut s, 1, Action::Defend { units: Picks::NONE });
        }
        assert_eq!(unit(&s, golem).sq, 7, "ineligible {ignored}");
        assert!(s.unit_index(prey).is_none());
        assert!(s.unit_index(hidden).is_some());
        assert_eq!(unit(&s, golem).damage, 1);
    }
}

#[test]
fn water_threshold_can_come_from_an_artifact_without_a_water_site() {
    let mut s = realm();
    for sq in 0..20 {
        site(&mut s, sq, 0, "Valley");
    }
    let bearer = s.players[0].avatar_unit_id;
    assert_eq!(s.thresholds_of(0).water, 0);
    artifact(&mut s, "Aquamarine Core", 0, surface(2), Some(bearer));
    assert_eq!(s.thresholds_of(0).water, 1);
    assert_eq!(s.terrain_masks().water, 0);
    site(&mut s, 6, 1, "Pond");
    assert_eq!(s.terrain_masks().water, 1 << 6);
    assert_eq!(s.thresholds_of(0).water, 1);
    assert_eq!(s.thresholds_of(1).water, 1);
}

#[test]
fn putting_a_card_in_hand_with_browse_does_not_trigger_chains() {
    use sorcery_engine::engine::Activation;
    let mut s = realm();
    let strongest = put(&mut s, "Bosk Troll", 0, surface(2));
    artifact(&mut s, "Chains of Prometheus", 1, surface(3), None);
    s.players[0].spellbook = vec![card("Blink"), card("Bone Spear")].into();
    cast_spell(&mut s, "Browse");
    act(&mut s, 0, Action::ChooseLookedDeckCard { slot: 0 });
    assert_eq!(s.players[0].hand, [card("Bone Spear")]);
    assert!(!unit(&s, strongest).tapped);
    let caster = s.players[0].avatar_unit_id;
    act(
        &mut s,
        0,
        Action::ActivateAbility {
            source_id: caster,
            ability: Activation::Printed {
                slot: 0,
                target_sq: None,
                target_unit: None,
            },
        },
    );
    assert_eq!(s.players[0].hand.len(), 2);
    assert!(unit(&s, strongest).tapped);
}

#[test]
fn playing_a_site_bypasses_the_spell_reaction_window() {
    let mut s = realm();
    s.sites[3] = None;
    put(&mut s, "Sturmgeist", 1, surface(1));
    put(&mut s, "Sturmgeist", 1, surface(7));
    let mut casting = s.clone();
    cast_spell(&mut casting, "Browse");
    assert_eq!(
        casting
            .actions(Player::P1)
            .iter()
            .filter(|action| matches!(action, Action::OrderCastReaction { .. }))
            .count(),
        2
    );
    s.players[0].hand.push(card("Valley"));
    act(&mut s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    assert!(s.players[0].hand.is_empty());
    assert_eq!(s.sites[3].unwrap().card, card("Valley"));
    assert!(!s.has_pending_response());
    assert_eq!(s.avatar_of(0).unwrap().life, 20);
}

#[test]
fn bosk_troll_strikes_for_three_and_dies_on_the_third_wound() {
    use sorcery_engine::effects::deal_damage_to_unit_id;
    use sorcery_engine::engine::strike_unit;
    let mut s = realm();
    let troll = put(&mut s, "Bosk Troll", 0, surface(6));
    let victim = put(&mut s, "Ten-tonne Slug", 1, surface(6));
    strike_unit(&mut s, troll, victim);
    assert_eq!(unit(&s, victim).damage, 3);
    for wounds in 1..=3 {
        deal_damage_to_unit_id(&mut s, troll, 1);
        settle(&mut s);
        assert_eq!(s.unit_index(troll).is_some(), wounds < 3);
    }
}

#[test]
fn power_reductions_stop_at_zero_on_each_side_of_split_power() {
    for (name, attack, defence) in [
        ("Bosk Troll", 3, 3),
        ("Blue Knight", 3, 2),
        ("White Knight", 3, 5),
    ] {
        let mut s = realm();
        let id = put(&mut s, name, 0, surface(6));
        for delta in -10i8..=4 {
            unit_mut(&mut s, id).power_mod = delta;
            let body = unit(&s, id);
            let adjust = |n: i16| (n + i16::from(delta)).max(0);
            assert_eq!(
                (s.unit_attack(body), s.unit_defence(body)),
                (adjust(attack), adjust(defence)),
                "{name} with {delta}"
            );
            assert!(s.unit_power(body) >= 0);
        }
    }
}

// Codex, Prevention Effect. Turtles stop the complete first hit, including
// Lance and Critical Strike. Neither modifier should leak onto the next hit.
#[test]
fn the_turtles_prevent_the_whole_replaced_strike_and_both_modifiers_are_spent() {
    use sorcery_engine::engine::strike_unit;
    for lance in [false, true] {
        for critical in [false, true] {
            let mut s = realm();
            let attacker = put(&mut s, "Foot Soldier", 0, surface(6));
            let victim = put(&mut s, "Tufted Turtles", 1, surface(6));
            if lance {
                artifact(&mut s, "Lance", 0, surface(6), Some(attacker));
            }
            if critical {
                cast_spell(&mut s, "Critical Strike");
            }
            strike_unit(&mut s, attacker, victim);
            let mut outcomes = vec![];
            if lance && critical {
                let modifiers = s.actions(Player::P0);
                assert_eq!(modifiers.len(), 2);
                for action in modifiers {
                    assert!(matches!(action, Action::ChooseDamageModifier { .. }));
                    let mut branch = s.clone();
                    act(&mut branch, 0, action);
                    outcomes.push(branch);
                }
            } else {
                outcomes.push(s);
            }
            for mut outcome in outcomes {
                assert!(!outcome.has_pending_response());
                assert_eq!(unit(&outcome, victim).damage, 0);
                assert!(outcome.artifacts.is_empty());
                strike_unit(&mut outcome, attacker, victim);
                assert_eq!(
                    unit(&outcome, victim).damage,
                    1,
                    "lance {lance}, critical {critical}"
                );
            }
        }
    }
}

#[test]
fn vivien_borrows_a_spellcasters_printed_abilities_and_omits_its_grants() {
    use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
    use sorcery_engine::cards::Keywords;
    let mut s = realm();
    let vivien = put(&mut s, "Vivien the Enchantress", 0, surface(6));
    let witch = put(&mut s, "Sea Witch", 1, surface(18));
    grant_abilities(
        &mut s,
        witch,
        card("Gyre Hippogriffs"),
        GrantDuration::ThisTurn,
    );
    assert!(s.unit_keywords(unit(&s, witch)).has(Keywords::AIRBORNE));
    let borrowed = s.unit_keywords(unit(&s, vivien));
    assert!(borrowed.has(Keywords::SUBMERGE));
    assert!(!borrowed.has(Keywords::AIRBORNE));
}

// King Arthur card FAQ. The Ring's owner retains control while an opponent
// carries it. Its bearer still gets the on-cast ability. Dropping it returns
// it to being uncontrolled. Compare the exception in Ownership and Control.
#[test]
fn king_arthur_returns_control_of_the_ring_but_leaves_the_bearer_ability() {
    let mut s = realm();
    put(&mut s, "King Arthur", 1, surface(18));
    let victim = put(&mut s, "Bosk Troll", 1, surface(7));
    let caster = s.players[0].avatar_unit_id;
    let ring = artifact(&mut s, "Ring of Morrigan", 1, surface(2), None);
    let item = ring.try_into().unwrap();
    act(
        &mut s,
        0,
        Action::PickUp {
            unit_id: caster,
            artifact_id: ring,
        },
    );
    let held_by = s.realm.controller(item);
    assert_eq!(s.realm.entity(item).unwrap().carrier(), Some(caster));
    cast_spell(&mut s, "Critical Strike");
    let player = s.action_player();
    act(
        &mut s,
        player,
        Action::ChooseTarget {
            target_id: Some(victim),
        },
    );
    assert_eq!(unit(&s, victim).damage, 1);
    pass_turn(&mut s);
    pass_turn(&mut s);
    act(
        &mut s,
        0,
        Action::Drop {
            unit_id: caster,
            artifact_id: ring,
        },
    );
    assert_eq!(s.realm.controller(item), None);
    assert_eq!(held_by, Some(1), "King Arthur returns control to the owner");
}

// Codex Pick Up, Basic Ability.
// A tapped, summoning-sick minion still has the action under Silence.
#[test]
fn pickup_is_a_basic_action_available_through_silence_but_lost_to_disable() {
    for holder in [0, 1] {
        let mut s = realm();
        let id = put(&mut s, "Bosk Troll", holder, surface(7));
        let item = artifact(&mut s, "Mix Aqua", 1 - holder, surface(7), None);
        cast_aura(&mut s, "Silence", 7);
        s.active_player = holder;
        unit_mut(&mut s, id).entered_turn = s.turn;
        unit_mut(&mut s, id).tapped = true;
        for disabled in [true, false] {
            let mut sample = s.clone();
            unit_mut(&mut sample, id).disabled = disabled;
            settle(&mut sample);
            assert!(unit(&sample, id).silenced);
            let pickup = Action::PickUp {
                unit_id: id,
                artifact_id: item,
            };
            assert_eq!(sample.actions(Player::try_from(holder).unwrap()).contains(&pickup), !disabled);
            assert_eq!(sample.apply(Player::try_from(holder).unwrap(), pickup).is_ok(), !disabled);
            assert!(unit(&sample, id).tapped);
            assert_eq!(sample.artifacts[0].carried_by, (!disabled).then_some(id));
        }
    }
}
