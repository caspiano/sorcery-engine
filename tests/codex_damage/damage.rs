use super::*;
use sorcery_engine::effects::{deal_damage_simultaneously, deal_damage_to_unit_id};
use sorcery_engine::engine::strike_unit;

// Codex, Damage, Die and End Phase. Ward prevents the first positive hit.
// A survived hit carries over to the next one only within the same turn.
#[test]
fn wounds_accumulate_up_to_power_and_clear_at_the_end_of_the_turn() {
    for (name, power) in [
        ("Foot Soldier", 1),
        ("Bosk Troll", 3),
        ("Amazon Warriors", 5),
    ] {
        let mut state = realm(0);
        let id = minion(&mut state, name, 1, 7);
        for ward in [false, true] {
            for first in 0..=power + 1 {
                for second in 0..=power + 1 {
                    let mut branch = state.clone();
                    get_mut(&mut branch, id).ward = ward;
                    let mut expected_ward = ward;
                    let mut wounds = 0;
                    for hit in [first, second] {
                        if expected_ward && hit > 0 {
                            expected_ward = false;
                        } else {
                            wounds += hit;
                        }
                        deal_damage_to_unit_id(&mut branch, id, hit);
                        settle(&mut branch);
                        assert_eq!(
                            branch.unit_index(id).is_some(),
                            wounds < power,
                            "{name} ward {ward} first {first} second {second}"
                        );
                        if wounds >= power {
                            break;
                        }
                        assert_eq!(get(&branch, id).damage, wounds);
                        assert_eq!(get(&branch, id).ward, expected_ward);
                    }
                    if wounds < power {
                        act(&mut branch, 0, Action::EndTurn);
                        assert_eq!(get(&branch, id).damage, 0);
                    }
                }
            }
        }
    }
}

// Codex, Life, Death's Door and Death Blow. All sources converge on the
// same turn boundary. Even lethal amounts give the rest of that turn.
#[test]
fn a_death_blow_requires_positive_damage_on_a_later_turn() {
    for player in 0..=1 {
        let state = realm(player);
        let id = state.players[player as usize].avatar_unit_id;
        for life in 1..=20 {
            for damage in [0, life - 1, life, life + 1, i16::MAX] {
                let mut branch = state.clone();
                get_mut(&mut branch, id).life = life;
                deal_damage_to_unit_id(&mut branch, id, damage);
                let left = (life - damage).max(0);
                assert_eq!(get(&branch, id).life, left);
                assert_eq!(get(&branch, id).deaths_door, left == 0);
                assert_eq!(branch.phase, Phase::Main);
                if left == 0 {
                    assert_eq!(get(&branch, id).door_turn, branch.turn);
                    deal_damage_to_unit_id(&mut branch, id, 1);
                    assert_eq!(branch.phase, Phase::Main);
                }
                act(&mut branch, player, Action::EndTurn);
                assert_eq!(
                    get(&branch, id).life,
                    left,
                    "end phase does not heal an Avatar"
                );
                deal_damage_to_unit_id(&mut branch, id, 0);
                assert_ne!(branch.phase, Phase::Over);
                deal_damage_to_unit_id(&mut branch, id, 1);
                assert_eq!(branch.phase == Phase::Over, left == 0);
                assert_eq!(branch.winner, (left == 0).then_some(1 - player));
            }
        }
    }
}

#[test]
fn simultaneous_death_blows_are_independent_of_active_player_and_hit_order() {
    for active in 0..=1 {
        for previous in 0..4 {
            for ward in 0..4 {
                for order in [[0, 1], [1, 0]] {
                    let mut state = realm(active);
                    let ids = order.map(|p| state.players[p].avatar_unit_id);
                    for seat in 0..=1 {
                        let id = state.players[seat].avatar_unit_id;
                        let turn = state.turn;
                        let avatar = get_mut(&mut state, id);
                        avatar.life = 0;
                        avatar.deaths_door = true;
                        avatar.door_turn = turn - u16::from(previous & (1 << seat) != 0);
                        avatar.ward = ward & (1 << seat) != 0;
                    }
                    deal_damage_simultaneously(&mut state, &ids, 1);
                    let blown = previous & !ward;
                    assert_eq!(state.phase == Phase::Over, blown != 0);
                    assert_eq!(
                        state.winner,
                        match blown {
                            1 => Some(1),
                            2 => Some(0),
                            _ => None,
                        }
                    );
                    assert!(ids.into_iter().all(|id| !get(&state, id).ward));
                }
            }
        }
    }
}

// Codex, Lethal. A prevented strike is still a strike, but it deals no damage.
#[test]
fn lethal_checks_the_amount_after_prevention() {
    for player in 0..=1 {
        for ward in [false, true] {
            for maidens in [false, true] {
                let mut state = realm(player);
                let vipers = minion(&mut state, "Pit Vipers", player, 7);
                let target = minion(&mut state, "Amazon Warriors", 1 - player, 7);
                if maidens {
                    minion(&mut state, "Shield Maidens", 1 - player, 6);
                }
                get_mut(&mut state, target).ward = ward;
                strike_unit(&mut state, vipers, target);
                settle(&mut state);
                assert_eq!(state.unit_index(target).is_some(), ward || maidens);
                if ward || maidens {
                    assert_eq!(get(&state, target).damage, 0);
                }
            }
        }
    }
}

fn tail_swing(state: &mut GameState) {
    use sorcery_engine::engine::Activation;
    let source_id = minion(state, "Southpaw Dyrodor", 0, 2);
    act(
        state,
        0,
        Action::ActivateAbility {
            source_id,
            ability: Activation::Printed {
                slot: 0,
                target_sq: None,
                target_unit: None,
            },
        },
    );
}

// Codex, Modifying Damage. The player controls the order for each instance,
// including damage from a printed ability and a spell with the same recipient.
#[test]
fn both_damage_modifier_orders_are_available_for_spells_and_printed_abilities() {
    use sorcery_engine::engine::DamageModifier;
    let mut missing = vec![];
    for (player, ability) in [(0, false), (1, false), (0, true), (1, true)] {
        let mut state = realm(player);
        state.sites[12] = None;
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        state.players[player as usize]
            .hand
            .push(card("Smoldering Hollow"));
        act(
            &mut state,
            player,
            Action::AvatarPlaySite {
                hand_idx: 0,
                sq: 12,
            },
        );
        state.active_player = 0;
        let target = minion(&mut state, "Amazon Warriors", player, 7);
        get_mut(&mut state, target).power_mod = 4;
        let prophet = minion(&mut state, "Doomsday Prophet", player, 12);
        if ability {
            tail_swing(&mut state);
        } else {
            let caster_id = state.players[0].avatar_unit_id;
            state.players[0].hand.push(card("Zap!"));
            act(
                &mut state,
                0,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id,
                    target_sq: Some(7),
                    target_unit: Some(target),
                },
            );
        }
        let incoming = if ability { 2 } else { 1 };
        let orders: Vec<_> = choices(&state, player)
            .into_iter()
            .filter(|a| matches!(a, Action::ChooseDamageModifier { .. }))
            .collect();
        if orders.len() != 2 {
            missing.push((player, if ability { "Dyrodor" } else { "Zap!" }));
            continue;
        }
        let double = Action::ChooseDamageModifier {
            unit_id: target,
            modifier: DamageModifier::Unit { unit_id: prophet },
        };
        assert!(orders.contains(&double));
        for action in orders {
            let mut branch = state.clone();
            act(&mut branch, player, action);
            let damage = if action == double {
                incoming * 2 + 1
            } else {
                (incoming + 1) * 2
            };
            assert_eq!(get(&branch, target).damage, damage);
        }
    }
    assert!(
        missing.is_empty(),
        "missing increase and double ordering for {missing:?}"
    );
}

// Codex, Modifying Damage and Preventing Damage. A grid is not targeted.
// Multiple mandatory redirects are still a choice of which one applies first.
#[test]
fn either_bruin_can_take_a_grid_hit_before_ward_is_spent() {
    use sorcery_engine::engine::DamageRedirect;
    let mut state = realm(0);
    let avatar = state.players[1].avatar_unit_id;
    get_mut(&mut state, avatar).sq = 7;
    let guards = [0, 1].map(|_| minion(&mut state, "Bruin", 1, 12));
    for id in guards {
        get_mut(&mut state, id).ward = true;
    }
    tail_swing(&mut state);
    for id in guards {
        let mut branch = state.clone();
        act(
            &mut branch,
            1,
            Action::ChooseDamageRedirect {
                from: avatar,
                choice: Some(DamageRedirect::Printed { unit_id: id }),
            },
        );
        assert_eq!(get(&branch, avatar).life, 20);
        for other in guards {
            assert_eq!(get(&branch, other).ward, other != id);
            assert_eq!(get(&branch, other).damage, 0);
        }
    }
}

#[test]
fn a_grid_hit_can_spend_either_printed_prevention_or_ward() {
    use sorcery_engine::engine::{DamagePrevention, PreventionKind};
    let mut missing = vec![];
    for player in 0..=1 {
        let mut state = realm(0);
        let target = minion(&mut state, "Tufted Turtles", player, 7);
        get_mut(&mut state, target).ward = true;
        tail_swing(&mut state);
        for effect in [
            DamagePrevention::Ward,
            DamagePrevention::Spend(PreventionKind::Printed),
        ] {
            let mut branch = state.clone();
            let action = Action::ChooseDamagePrevention {
                unit_id: target,
                effect,
            };
            if !choices(&state, player).contains(&action) {
                missing.push((player, effect));
                continue;
            }
            act(&mut branch, player, action);
            assert_eq!(get(&branch, target).ward, effect != DamagePrevention::Ward);
            assert_eq!(get(&branch, target).damage, 0);
        }
    }
    assert!(
        missing.is_empty(),
        "missing prevention choices for {missing:?}"
    );
}

#[test]
fn marked_minions_cannot_be_saved_by_healing_or_trigger_twice() {
    use sorcery_engine::effects::{
        EffectCtx, HookFn, HookKind, ScriptRegistry, kill_minion, sacrifice_minion,
    };
    // Give a normally vanilla minion a Deathrite to exercise the same mark at each
    // stage of settlement. Keep the fixture independent from card-specific triggers.
    struct Witness;
    impl ScriptRegistry for Witness {
        fn deathrite(&self, c: CardId) -> Option<HookFn> {
            (c == card("Bosk Troll")).then_some(|state: &mut GameState, ctx: &EffectCtx| {
                let id = ctx.source_unit.unwrap();
                let unit = get_mut(state, id);
                unit.damage = 0;
                unit.power_mod += 3;
                assert_eq!(
                    unit.power_mod, 3,
                    "a second Deathrite fired for the same mark"
                );
                kill_minion(state, id);
                sacrifice_minion(state, id);
                assert!(state.players.iter().all(|p| p.cemetery.is_empty()));
            })
        }
    }
    for owner in 0..=1 {
        for cause in ["damage", "destroy", "sacrifice"] {
            let mut state = realm(0);
            let id = minion(&mut state, "Bosk Troll", owner, 7);
            match cause {
                "damage" => deal_damage_to_unit_id(&mut state, id, 3),
                "destroy" => kill_minion(&mut state, id),
                _ => sacrifice_minion(&mut state, id),
            }
            let mut trace = vec![];
            check_state_based_with::<true, _>(&mut state, &Witness, &mut trace);
            assert_eq!(
                trace
                    .iter()
                    .filter(|hit| hit.hook_kind == HookKind::Deathrite)
                    .count(),
                1
            );
            assert!(state.unit_index(id).is_none());
            assert_eq!(
                state.players[owner as usize].cemetery.as_slice(),
                [card("Bosk Troll")]
            );
        }
    }
}

#[test]
fn setting_life_ignores_healing_reduction_and_cannot_lift_deaths_door() {
    for low in 0..=20 {
        let mut state = realm(0);
        for sq in 1..=3 {
            state.sites[sq as usize] = Some(Site::played(card("Pond"), 0, sq));
        }
        state.sites[7] = Some(Site::played(card("River of Blood"), 0, 7));
        let caster_id = state.players[0].avatar_unit_id;
        deal_damage_to_unit_id(&mut state, caster_id, 20 - low);
        settle(&mut state);
        state.players[0].hand.push(card("Twist of Fate"));
        state.gain_mana(0, 20);
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_unit: None,
                target_sq: None,
            },
        );
        assert_eq!(
            state.avatar_of(0).unwrap().life,
            if low == 0 { 0 } else { 20 }
        );
        assert_eq!(state.avatar_of(1).unwrap().life, low);
        assert_eq!(state.avatar_of(0).unwrap().deaths_door, low == 0);
    }
}
