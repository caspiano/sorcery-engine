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

// Codex, Damage Grid. The printed cone widens 1, 3, 5 squares, for 5,
// 3 and 1 damage. Clipping at an edge preserves the remaining rows.
// No location in this grid is a target.
#[test]
fn every_cone_origin_and_direction_hits_only_its_surface_rows_and_ignores_site_ward() {
    use sorcery_engine::grid::CardinalDirection::{East, North, South, West};
    for origin in 0..20u8 {
        let mut s = realm(0);
        for sq in 0..20u8 {
            let mut site = Site::played(card("Wasteland"), u8::from(sq >= 5), sq);
            site.ward = true;
            s.sites[sq as usize] = Some(site);
        }
        let caster_id = s.players[0].avatar_unit_id;
        get_mut(&mut s, caster_id).sq = origin;
        let probes: Vec<_> = (0..20u8)
            .map(|sq| {
                let id = minion(&mut s, "Ten-tonne Slug", 1, sq);
                get_mut(&mut s, id).stealth = true;
                id
            })
            .collect();
        let below = summon_token_at(&mut s, "Cave Trolls", 1, 7, Region::Underground).unwrap();
        s.players[0].hand.push(card("Cone of Flame"));
        s.gain_mana(0, 10);
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_unit: None,
            target_sq: None,
        };
        act(&mut s, 0, cast);
        for (direction, x, y) in [(North, 0, 1), (East, 1, 0), (South, 0, -1), (West, -1, 0)] {
            let mut branch = s.clone();
            act(&mut branch, 0, Action::ChooseDirection { direction });
            for (sq, &id) in probes.iter().enumerate() {
                let dx = sq as i16 % 5 - i16::from(origin % 5);
                let dy = sq as i16 / 5 - i16::from(origin / 5);
                let row = dx * x + dy * y;
                let width = (dx * y - dy * x).abs();
                let expected = if row > width && row <= 3 {
                    7 - 2 * row
                } else {
                    0
                };
                let unit = get(&branch, id);
                assert_eq!(
                    unit.damage, expected,
                    "origin={origin} {direction:?} at {sq}"
                );
                assert!(unit.stealth && branch.sites[sq].unwrap().ward);
            }
            assert_eq!(get(&branch, below).damage, 0);
        }
    }
}

// Fire Harpoons! is a targeted, damaging effect followed by a move and a draw.
// The redirection affects only the damage, never the location of the pull.
#[test]
fn each_redirect_is_chosen_before_the_original_target_is_pulled_and_the_caster_draws() {
    use sorcery_engine::engine::{DamageRedirect, DeckChoice};
    for player in 0..=1 {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        get_mut(&mut state, caster_id).sq = 6;
        state.sites[7] = Some(Site::played(card("Pond"), 0, 7));
        let victim = minion(&mut state, "Sedge Crabs", player, 7);
        let guards = [8, 12].map(|sq| minion(&mut state, "Sir Gawain", player, sq));
        for id in guards {
            get_mut(&mut state, id).ward = true;
        }
        state.players[0].hand.push(card("Fire Harpoons!"));
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: Some(victim),
            },
        );
        assert_eq!(
            get(&state, victim).sq,
            7,
            "resolve all damage choices before pulling"
        );
        assert!(state.players[0].hand.is_empty());
        for id in guards {
            let mut branch = state.clone();
            act(
                &mut branch,
                player,
                Action::ChooseDamageRedirect {
                    from: victim,
                    choice: Some(DamageRedirect::Printed { unit_id: id }),
                },
            );
            assert_eq!(
                (get(&branch, victim).damage, get(&branch, victim).sq),
                (0, 6)
            );
            for (ally, sq) in guards.into_iter().zip([8, 12]) {
                let u = get(&branch, ally);
                assert_eq!((u.sq, u.damage, u.ward), (sq, 0, ally != id));
            }
            act(&mut branch, 0, Action::DeclareDrawSplit { sites: 0 });
            act(
                &mut branch,
                0,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
            );
            assert_eq!(branch.players[0].hand, [card("Bosk Troll")]);
            assert_eq!(
                branch.players[0].cemetery.as_slice(),
                [card("Fire Harpoons!")]
            );
        }
    }
}

// Forced Movement and the Fire Harpoons! FAQ. A cross-region pull still enters
// a site and respects immunities. The independent draw is never conditional.
#[test]
fn harpoons_cross_regions_but_still_respect_protection_and_entry_rules() {
    use sorcery_engine::engine::DeckChoice;
    for (name, region, site, ward, pulled) in [
        ("Sedge Crabs", Region::Surface, "Dark Alley", false, true),
        ("Tide Naiads", Region::Underwater, "Dark Alley", false, true),
        ("Talamh Dreig", Region::Surface, "Dark Alley", false, false),
        (
            "Sedge Crabs",
            Region::Surface,
            "Gnome Hollows",
            false,
            false,
        ),
        ("Tide Naiads", Region::Underwater, "Dark Alley", true, false),
    ] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        get_mut(&mut state, caster_id).sq = 6;
        state.sites[6] = Some(Site::played(card(site), 0, 6));
        state.sites[7] = Some(Site::played(card("Pond"), 0, 7));
        let victim = summon_token_at(&mut state, name, 1, 7, region).unwrap();
        get_mut(&mut state, victim).ward = ward;
        state.players[0].hand.push(card("Fire Harpoons!"));
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: Some(victim),
            },
        );
        let unit = get(&state, victim);
        assert_eq!((unit.damage, unit.ward), (i16::from(!ward), false));
        let expected = if pulled {
            (6, Region::Surface)
        } else {
            (7, region)
        };
        assert_eq!((unit.sq, unit.region), expected, "{name} into {site}");
        assert_eq!(unit.stealth, pulled, "{name} into {site}");
        act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
        act(
            &mut state,
            0,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert_eq!(state.players[0].hand, [card("Bosk Troll")]);
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            [card("Fire Harpoons!")]
        );
    }
}

fn critical_realm(doubles: u8) -> GameState {
    let mut state = realm(0);
    state.sites[0] = Some(Site::played(card("Active Volcano"), 0, 0));
    let caster_id = state.players[0].avatar_unit_id;
    for _ in 0..doubles {
        state.gain_mana(0, 5);
        state.players[0].hand = vec![card("Critical Strike")];
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
    }
    state
}

// Codex §69 lists Lance and Critical Strike alongside other damage modifiers.
// Branch through every offered order and compare the actual final wounds to
// arithmetic independent of the combat and projectile implementations.
fn strike_orders(ranged: bool, lance: bool, doubles: u8, other: Option<(&str, u8)>) -> Vec<i16> {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::grid::CardinalDirection;

    let mut state = critical_realm(doubles);
    let sq = if ranged { 7 } else { 8 };
    let attacker_id = minion(&mut state, "Belmotte Longbowmen", 0, sq);
    let target_id = minion(&mut state, "Foot Soldier", 1, 8);
    get_mut(&mut state, target_id).power_mod = 50;
    if lance {
        conjure_artifact_for(
            &mut state,
            "Lance",
            0,
            sq,
            Region::Surface,
            Some(attacker_id),
        );
    }
    if let Some((name, owner)) = other {
        // The Mask covers the target but cannot oblige the archer to move.
        let at = if name == "Mask of Mayhem" { 9 } else { sq };
        conjure_artifact_for(&mut state, name, owner, at, Region::Surface, None);
    }
    let action = if ranged {
        Action::ShootRanged {
            unit_id: attacker_id,
            direction: CardinalDirection::East,
        }
    } else {
        Action::AttackUnit {
            attacker_id,
            target_id,
        }
    };
    act(&mut state, 0, action);
    let mut branches = vec![state];
    let mut amounts = Vec::new();
    while let Some(state) = branches.pop() {
        if !state.has_pending_response() {
            assert!(state.artifacts.iter().all(|a| a.card != card("Lance")));
            amounts.push(get(&state, target_id).damage);
            continue;
        }
        let offers = choices(&state, 0);
        assert!(!offers.is_empty());
        for action in offers {
            assert!(
                matches!(action, Action::ChooseDamageModifier { unit_id, .. } if unit_id == target_id),
                "{action:?}"
            );
            let mut branch = state.clone();
            act(&mut branch, 0, action);
            branches.push(branch);
        }
    }
    amounts.sort_unstable();
    amounts.dedup();
    amounts
}

#[test]
fn a_lance_can_apply_before_or_after_a_mask_on_a_fight_or_ranged_strike() {
    for ranged in [false, true] {
        assert_eq!(
            strike_orders(ranged, true, 0, Some(("Mask of Mayhem", 0))),
            [7, 8]
        );
        assert_eq!(
            strike_orders(ranged, true, 0, Some(("Mask of Mayhem", 1))),
            [8]
        );
    }
}

#[test]
fn critical_strikes_can_be_ordered_with_each_lance_or_harp() {
    for ranged in [false, true] {
        assert_eq!(
            strike_orders(ranged, false, 1, Some(("Golden Harp", 0))),
            [2, 4]
        );
        assert_eq!(
            strike_orders(ranged, false, 1, Some(("Golden Harp", 1))),
            [2]
        );
        assert_eq!(strike_orders(ranged, true, 1, None), [7, 8]);
        assert_eq!(strike_orders(ranged, true, 2, None), [13, 14, 16]);
    }
}

// Codex §242. Two simultaneous strikes each count as the next strike.
// Each hit permits its own order. The Lance breaks only after both.
#[test]
fn simultaneous_strikes_order_the_same_lance_and_spell_independently() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::DamageModifier;
    let mut start = critical_realm(1);
    let striker = minion(&mut start, "Bosk Troll", 0, 7);
    let targets = [0, 1].map(|_| minion(&mut start, "Ten-tonne Slug", 1, 7));
    for target in targets {
        get_mut(&mut start, target).power_mod = 4;
    }
    conjure_artifact_for(&mut start, "Lance", 0, 7, Region::Surface, Some(striker));
    start.gain_mana(0, 5);
    start.players[0].hand = vec![card("Spin Attack")];
    let caster_id = start.players[0].avatar_unit_id;
    act(
        &mut start,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: Some(striker),
        },
    );
    for orders in 0..4 {
        let mut state = start.clone();
        for (slot, target) in targets.into_iter().enumerate() {
            let lance_first = orders & (1 << slot) != 0;
            let offers = choices(&state, 0);
            assert_eq!(offers.len(), 2, "{offers:?}");
            let choice = offers.into_iter().find(|action| matches!(action,
                Action::ChooseDamageModifier { unit_id, modifier }
                    if *unit_id == target && matches!(modifier, DamageModifier::Artifact { .. }) == lance_first
            )).unwrap();
            act(&mut state, 0, choice);
        }
        assert!(!state.has_pending_response());
        assert!(state.artifacts.is_empty());
        for (slot, target) in targets.into_iter().enumerate() {
            assert_eq!(get(&state, target).damage, 7 + ((orders >> slot) & 1));
        }
    }
}

#[test]
fn a_site_splits_its_strike_without_spending_the_next_allys_doubling() {
    use sorcery_engine::effects::conjure_artifact_for;
    let mut state = critical_realm(1);
    state.sites[7] = Some(Site::played(card("Free City"), 0, 7));
    let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
    let guard = minion(&mut state, "Amazon Warriors", 1, 7);
    // Neither the target's weapon nor the minimum for nearby units applies
    // when the source is a site.
    conjure_artifact_for(
        &mut state,
        "Grim Guisarme",
        1,
        7,
        Region::Surface,
        Some(target_id),
    );
    conjure_artifact_for(&mut state, "Panpipes of Pnom", 0, 7, Region::Surface, None);
    act(
        &mut state,
        0,
        Action::SiteAttack {
            at: surface(7),
            target_id,
        },
    );
    let units = 1 << state.unit_index(guard).unwrap();
    act(&mut state, 1, Action::Defend { units });
    act(&mut state, 1, Action::StayInFight { stay: true });
    act(
        &mut state,
        0,
        Action::AllocateDamage {
            target_id,
            amount: 2,
        },
    );
    assert_eq!(get(&state, target_id).damage, 2);
    assert_eq!(get(&state, guard).damage, 1);

    let attacker_id = minion(&mut state, "Bosk Troll", 0, 15);
    let target_id = minion(&mut state, "Ten-tonne Slug", 1, 15);
    act(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    assert_eq!(get(&state, target_id).damage, 6);
}

// Codex §99.6 and §241. A guard allocated zero damage is still struck.
#[test]
fn a_guard_assigned_zero_by_a_site_still_gets_the_hollows_increase() {
    for original in [false, true] {
        let mut state = realm(0);
        state.sites[7] = Some(Site::played(card("Free City"), 0, 7));
        state.sites[6] = None;
        state.players[0].hand = vec![card("Smoldering Hollow")];
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
        let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
        let guard = minion(&mut state, "Amazon Warriors", 1, 7);
        act(
            &mut state,
            0,
            Action::SiteAttack {
                at: surface(7),
                target_id,
            },
        );
        let units = 1 << state.unit_index(guard).unwrap();
        act(&mut state, 1, Action::Defend { units });
        act(&mut state, 1, Action::StayInFight { stay: true });
        let (full, zero) = if original {
            (target_id, guard)
        } else {
            (guard, target_id)
        };
        act(
            &mut state,
            0,
            Action::AllocateDamage {
                target_id: full,
                amount: 3,
            },
        );
        assert_eq!(get(&state, full).damage, 4);
        assert_eq!(get(&state, zero).damage, 1);
    }
}

// §8 and the Free City FAQ. Free City strikes for three but remains a
// site. The first actual ally may still order the cap and doubling.
#[test]
fn only_the_next_unit_orders_harp_and_critical_strike_after_a_site_strike() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::DamageModifier;
    let mut state = critical_realm(1);
    state.sites[7] = Some(Site::played(card("Free City"), 0, 7));
    let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
    conjure_artifact_for(&mut state, "Golden Harp", 0, 7, Region::Surface, None);
    let harp = DamageModifier::Artifact {
        artifact_id: state.artifacts[0].id,
    };
    act(
        &mut state,
        0,
        Action::SiteAttack {
            at: surface(7),
            target_id,
        },
    );
    assert!(!state.has_pending_response());
    assert_eq!(get(&state, target_id).damage, 3);
    let attacker_id = minion(&mut state, "Bosk Troll", 0, 13);
    let target_id = minion(&mut state, "Ten-tonne Slug", 1, 13);
    act(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    let select = |modifier| Action::ChooseDamageModifier {
        unit_id: target_id,
        modifier,
    };
    assert_eq!(choices(&state, 0).len(), 2);
    for (first, expected) in [(harp, 4), (DamageModifier::CriticalStrike { copy: 0 }, 2)] {
        let mut branch = state.clone();
        act(&mut branch, 0, select(first));
        assert!(!branch.has_pending_response());
        assert_eq!(get(&branch, target_id).damage, expected);
    }
}

fn striking_city() -> (GameState, u16, u16) {
    let mut state = realm(0);
    state.sites[7] = Some(Site::played(card("City of Souls"), 1, 7));
    let attacker_id = minion(&mut state, "Bosk Troll", 0, 7);
    let receiver = minion(&mut state, "Amazon Warriors", 1, 16);
    (state, attacker_id, receiver)
}

fn redirect_site_strike(state: &mut GameState, attacker_id: u16, id: u16) {
    act(state, 0, Action::AttackSite { attacker_id, sq: 7 });
    act(
        state,
        0,
        Action::ChooseEntity {
            entity_id: Some(id),
        },
    );
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
}

// Redirection changes who receives strike damage, not how it was dealt.
// A Helmet can stop it, and the bearer may spend Ward instead.
#[test]
fn a_helmet_can_prevent_a_redirected_site_strike() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::DamagePrevention;
    for ward in [false, true] {
        let (mut state, attacker_id, receiver) = striking_city();
        conjure_artifact_for(
            &mut state,
            "Goswhit Helmet",
            1,
            16,
            Region::Surface,
            Some(receiver),
        );
        let artifact_id = state.artifacts[0].id;
        get_mut(&mut state, receiver).ward = ward;
        redirect_site_strike(&mut state, attacker_id, receiver);
        if ward {
            let prevent = |effect| Action::ChooseDamagePrevention {
                unit_id: receiver,
                effect,
            };
            assert_eq!(choices(&state, 1).len(), 2);
            let mut alternate = state.clone();
            act(&mut alternate, 1, prevent(DamagePrevention::Ward));
            assert!(!get(&alternate, receiver).ward);
            assert_eq!(get(&alternate, receiver).damage, 0);
            assert_eq!(alternate.artifacts.len(), 1);
            act(
                &mut state,
                1,
                prevent(DamagePrevention::ReturnArtifact { artifact_id }),
            );
        }
        assert_eq!(get(&state, receiver).damage, 0);
        assert_eq!(get(&state, receiver).ward, ward);
        assert!(state.artifacts.is_empty());
        assert_eq!(state.players[1].hand, [card("Goswhit Helmet")]);
    }
}

#[test]
fn a_redirected_site_strike_is_not_doubled_as_a_non_strike() {
    let (mut state, attacker_id, receiver) = striking_city();
    minion(&mut state, "Doomsday Prophet", 1, 17);
    get_mut(&mut state, receiver).power_mod = 5;
    redirect_site_strike(&mut state, attacker_id, receiver);
    assert_eq!(get(&state, receiver).damage, 3);
}

// A second redirection still belongs to the attack. Only a positive hit
// killing its actual recipient earns Screaming Skull's untap.
#[test]
fn a_city_strike_can_be_redirected_again_and_credits_only_the_final_hit() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::DamageRedirect;

    for ward in [false, true] {
        let (mut start, attacker_id, _) = striking_city();
        get_mut(&mut start, attacker_id).power_mod = 3;
        conjure_artifact_for(
            &mut start,
            "Screaming Skull",
            0,
            7,
            Region::Surface,
            Some(attacker_id),
        );
        let guard = minion(&mut start, "Royal Bodyguard", 1, 18);
        get_mut(&mut start, guard).ward = ward;
        let from = start.players[1].avatar_unit_id;
        redirect_site_strike(&mut start, attacker_id, from);
        assert_eq!(choices(&start, 1).len(), 2);
        for redirect in [false, true] {
            let mut state = start.clone();
            let choice = redirect.then_some(DamageRedirect::Printed { unit_id: guard });
            act(&mut state, 1, Action::ChooseDamageRedirect { from, choice });
            assert_eq!(
                state.avatar_of(1).unwrap().life,
                if redirect { 20 } else { 14 }
            );
            assert_eq!(state.unit_index(guard).is_none(), redirect && !ward);
            assert_eq!(get(&state, attacker_id).tapped, !redirect || ward);
            assert!(!state.has_pending_response());
        }
    }
}

#[test]
fn a_ground_slam_site_strike_keeps_its_strike_prevention_without_counting_as_an_attack() {
    use sorcery_engine::effects::conjure_artifact_for;
    for helmet in [false, true] {
        let (mut state, attacker_id, receiver) = striking_city();
        state.sites[1] = Some(Site::played(card("Active Volcano"), 0, 1));
        state.players[0].hand = vec![card("Ground Slam")];
        state.gain_mana(0, 5);
        get_mut(&mut state, attacker_id).tapped = true;
        get_mut(&mut state, attacker_id).power_mod = 3;
        conjure_artifact_for(
            &mut state,
            "Screaming Skull",
            0,
            7,
            Region::Surface,
            Some(attacker_id),
        );
        if helmet {
            conjure_artifact_for(
                &mut state,
                "Goswhit Helmet",
                1,
                16,
                Region::Surface,
                Some(receiver),
            );
        }
        let caster_id = state.players[0].avatar_unit_id;
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(7),
                target_unit: Some(attacker_id),
            },
        );
        act(
            &mut state,
            0,
            Action::ChooseEntity {
                entity_id: Some(receiver),
            },
        );
        assert_eq!(state.unit_index(receiver).is_some(), helmet);
        assert_eq!(
            state.players[1].hand.contains(&card("Goswhit Helmet")),
            helmet
        );
        assert!(get(&state, attacker_id).tapped);
    }
}

// §§68.2, 95.2–5. The last point is dealt by an end trigger. Healing before
// that hit saves a doomed unit, while losing the buff before healing kills a survivor.
#[test]
fn end_trigger_hits_precede_healing_and_healing_precedes_expiry() {
    for active in 0..=1 {
        for owner in 0..=1 {
            for wounds in 0..=4 {
                let mut s = realm(active);
                minion(&mut s, "Redbreast Robin", active, 7);
                let target = minion(&mut s, "Bosk Troll", owner, 7);
                get_mut(&mut s, target).temp_power = 2;
                get_mut(&mut s, target).damage = wounds;
                let avatar = s.players[(1 - active) as usize].avatar_unit_id;
                get_mut(&mut s, avatar).sq = 7;
                assert_eq!(s.unit_defence(get(&s, target)), 5);
                act(&mut s, active, Action::EndTurn);
                assert_eq!(s.active_player, 1 - active);
                assert_eq!(get(&s, avatar).life, 19);
                assert_eq!(s.unit_index(target).is_none(), wounds == 4);
                if wounds < 4 {
                    assert_eq!(get(&s, target).damage, 0);
                    assert_eq!(s.unit_defence(get(&s, target)), 3);
                }
            }
        }
    }
}

// §133.1. Triggered damage from the unit uses Lethal, while a fully
// prevented hit cannot kill the target.
#[test]
fn lethal_applies_to_a_triggered_hit_only_when_damage_gets_through() {
    use sorcery_engine::cards::Keywords;
    for active in 0..=1 {
        for lethal in [false, true] {
            for ward in [false, true] {
                let mut s = realm(active);
                let source = minion(&mut s, "Redbreast Robin", active, 7);
                if lethal {
                    get_mut(&mut s, source).extra_keywords.0 |= Keywords::LETHAL;
                }
                let victim = minion(&mut s, "Amazon Warriors", 1 - active, 7);
                get_mut(&mut s, victim).ward = ward;
                act(&mut s, active, Action::EndTurn);
                assert_eq!(s.active_player, 1 - active);
                assert_eq!(
                    s.unit_index(victim).is_none(),
                    lethal && !ward,
                    "lethal {lethal}, Ward {ward}"
                );
                if !lethal || ward {
                    assert!(!get(&s, victim).ward);
                    assert_eq!(get(&s, victim).damage, 0);
                }
            }
        }
    }
}

// Exhaust every legal split and modifier order. Track wounds on one
// defender and either wounds on a second unit or life lost via Free City.
fn split_outcomes(
    start: GameState,
    first: u16,
    second: Option<u16>,
) -> std::collections::BTreeSet<[i16; 2]> {
    let mut outcomes = std::collections::BTreeSet::new();
    let mut branches = vec![start];
    while let Some(state) = branches.pop() {
        if !state.has_pending_response() {
            assert!(state.artifacts.is_empty());
            let other = match second {
                Some(id) => get(&state, id).damage,
                None => 20 - state.avatar_of(1).unwrap().life,
            };
            outcomes.insert([get(&state, first).damage, other]);
            continue;
        }
        let offers = choices(&state, 0);
        assert!(!offers.is_empty());
        for action in offers {
            assert!(
                matches!(
                    action,
                    Action::AllocateDamage { .. }
                        | Action::StrikeDefendingSite
                        | Action::ChooseDamageModifier { .. }
                ),
                "{action:?}"
            );
            let mut branch = state.clone();
            act(&mut branch, 0, action);
            branches.push(branch);
        }
    }
    outcomes
}

// §§69, 128, 240. Dividing a strike never duplicates a Lance. Even when
// one recipient is assigned zero, the player can still order +1 before or
// after their own doubling on the other recipient.
#[test]
fn split_strikes_keep_each_lance_orderable_once_across_all_recipients() {
    for lances in 1..=2 {
        for doubles in 0..=1 {
            let mut start = critical_realm(doubles);
            let attacker_id = minion(&mut start, "Bosk Troll", 0, 7);
            let targets = [0, 1].map(|_| minion(&mut start, "Ten-tonne Slug", 1, 7));
            for target in targets {
                get_mut(&mut start, target).power_mod = 15;
            }
            for _ in 0..lances {
                sorcery_engine::effects::conjure_artifact_for(
                    &mut start,
                    "Lance",
                    0,
                    7,
                    Region::Surface,
                    Some(attacker_id),
                );
            }
            let [target_id, guard] = targets;
            act(
                &mut start,
                0,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            let units = 1 << start.unit_index(guard).unwrap();
            act(&mut start, 1, Action::Defend { units });
            act(&mut start, 1, Action::StayInFight { stay: true });
            let outcomes = split_outcomes(start, target_id, Some(guard));
            // Each point of printed power is doubled. A Lance adds either
            // one or two to just one share, depending on the chosen order.
            let mut expected = std::collections::BTreeSet::new();
            let factor = 1 << doubles;
            for left in 0..=3 {
                for own in 0..=lances {
                    let other = lances - own;
                    for a in own..=own * factor {
                        for b in other..=other * factor {
                            expected.insert([left * factor + a, (3 - left) * factor + b]);
                        }
                    }
                }
            }
            assert_eq!(outcomes, expected, "{lances} lances, {doubles} doublings");
        }
    }
}

// §§128.8–10, 240. Free City is a site even when it defends beside a
// unit. All Lance bonuses must go to units, and none may be discarded.
#[test]
fn split_strikes_cannot_assign_a_lance_to_a_defending_site() {
    for lances in 0..=2 {
        let mut start = realm(0);
        start.sites[7] = Some(Site::played(card("Free City"), 1, 7));
        let attacker_id = minion(&mut start, "Bosk Troll", 0, 7);
        let guard = minion(&mut start, "Ten-tonne Slug", 1, 7);
        for _ in 0..lances {
            sorcery_engine::effects::conjure_artifact_for(
                &mut start,
                "Lance",
                0,
                7,
                Region::Surface,
                Some(attacker_id),
            );
        }
        act(&mut start, 0, Action::AttackSite { attacker_id, sq: 7 });
        act(&mut start, 1, Action::DefendWithSite);
        let units = 1 << start.unit_index(guard).unwrap();
        act(&mut start, 1, Action::Defend { units });
        // Check submitted actions too. Neither assigning the entire pool
        // nor leaving the excess as a remainder may waste a Lance.
        for amount in 0..lances {
            let invalid = if amount == 0 {
                Action::StrikeDefendingSite
            } else {
                Action::AllocateDamage {
                    target_id: guard,
                    amount,
                }
            };
            let before = choices(&start, 0);
            assert!(!before.contains(&invalid));
            assert!(
                apply_action_with::<false, _>(&mut start, 0, invalid, &*CARDS, &mut vec![])
                    .is_err()
            );
            assert_eq!(choices(&start, 0), before);
        }
        let outcomes = split_outcomes(start, guard, None);
        let expected = (0..=3).map(|site| [3 + lances - site, site]).collect();
        assert_eq!(outcomes, expected, "{lances} lances");
    }
}

// Even a saturated damage pool must reserve the Lance for a unit.
#[test]
fn a_saturated_split_pool_still_reserves_each_lance_for_a_unit() {
    let mut state = realm(0);
    for i in 0..3 {
        state.sites[i] = Some(Site::played(card("Wasteland"), 0, i as u8));
    }
    state.sites[7] = Some(Site::played(card("Free City"), 1, 7));
    let attacker_id = minion(&mut state, "Bosk Troll", 0, 7);
    let guard = minion(&mut state, "Ten-tonne Slug", 1, 7);
    // Exercise the engine's i16 boundary without prescribing a deck list.
    for _ in 0..14 {
        cast_unbound(&mut state, "Warp Spasm");
        act(
            &mut state,
            0,
            Action::ChooseUnit {
                unit_id: attacker_id,
            },
        );
    }
    assert_eq!(state.unit_attack(get(&state, attacker_id)), i16::MAX);
    for _ in 0..2 {
        sorcery_engine::effects::conjure_artifact_for(
            &mut state,
            "Lance",
            0,
            7,
            Region::Surface,
            Some(attacker_id),
        );
    }
    act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
    act(&mut state, 1, Action::DefendWithSite);
    let units = 1 << state.unit_index(guard).unwrap();
    act(&mut state, 1, Action::Defend { units });
    let give = |amount| Action::AllocateDamage {
        target_id: guard,
        amount,
    };
    let options = choices(&state, 0);
    assert!(!options.contains(&Action::StrikeDefendingSite));
    assert!(!options.contains(&give(1)));
    act(&mut state, 0, give(2));
    assert_eq!(get(&state, guard).damage, 2);
    assert!(state.artifacts.is_empty());
    assert_eq!(state.avatar_of(1).unwrap().life, 0);
}

// §80.2. A marked unit can remain in the realm during a Deathrite,
// but cannot be chosen for a second destruction.
#[test]
fn mordred_cannot_choose_a_marked_minion_that_is_still_in_the_realm() {
    for active in 0..=1 {
        for owner in 0..=1 {
            let mut s = realm(active);
            let mordred = minion(&mut s, "Sir Mordred", owner, 6);
            let victim = minion(&mut s, "Brown Bears", 1 - owner, 7);
            let first = minion(&mut s, "Bosk Troll", 1 - owner, 7);
            let second = minion(&mut s, "Amazon Warriors", 1 - owner, 11);
            deal_damage_simultaneously(&mut s, &[mordred, victim], 10);
            settle(&mut s);
            assert!(!get(&s, victim).is_alive());
            assert!(s.players.iter().all(|p| p.cemetery.is_empty()));
            let pick = |id| Action::ChooseEntity {
                entity_id: Some(id),
            };
            let before = choices(&s, owner);
            assert_eq!(before, [pick(first), pick(second)]);
            assert!(
                apply_action_with::<false, _>(&mut s, owner, pick(victim), &*CARDS, &mut vec![])
                    .is_err()
            );
            assert_eq!(choices(&s, owner), before);
            act(&mut s, owner, pick(first));
            assert!(!s.has_pending_response());
            assert!(s.unit_index(second).is_some());
            assert!(s.unit_index(first).is_none());
            let fallen = &s.players[(1 - owner) as usize].cemetery;
            assert_eq!(fallen.len(), 2);
            assert!(fallen.contains(&card("Bosk Troll")));
            assert!(fallen.contains(&card("Brown Bears")));
            assert_eq!(
                s.players[owner as usize].cemetery.as_slice(),
                [card("Sir Mordred")]
            );
        }
    }
}

fn free_city_with_hollow(hollow: bool) -> GameState {
    let mut state = realm(0);
    state.sites[7] = Some(Site::played(card("Free City"), 0, 7));
    if hollow {
        state.sites[6] = None;
        state.players[0].hand.push(card("Smoldering Hollow"));
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    }
    state
}

fn site_protection(state: &mut GameState, id: u16, source: Option<&str>) {
    let bearer = *get(state, id);
    if let Some(name) = source {
        if name == "Highgate Guide" {
            let guide = minion(state, name, bearer.controller, bearer.sq + 5);
            get_mut(state, guide).tapped = true;
        } else {
            sorcery_engine::effects::conjure_artifact_for(
                state,
                name,
                bearer.controller,
                bearer.sq,
                bearer.region,
                Some(id),
            );
        }
    }
    settle(state);
}

// §§18.4, 195.2. The announced target of a site attack must be legal.
// A defender can still join under §76.8.
#[test]
fn a_striking_site_cannot_declare_an_attack_on_a_unit_protected_from_sites() {
    for protection in [None, Some("Key to the City"), Some("Highgate Guide")] {
        let mut state = free_city_with_hollow(false);
        let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
        site_protection(&mut state, target_id, protection);
        let attack = Action::SiteAttack {
            at: surface(7),
            target_id,
        };
        let offered = choices(&state, 0);
        let allowed = protection.is_none();
        assert_eq!(offered.contains(&attack), allowed, "{protection:?}");
        assert_eq!(
            apply_action_with::<false, _>(&mut state, 0, attack, &*CARDS, &mut vec![]).is_ok(),
            allowed
        );
        if !allowed {
            assert_eq!(choices(&state, 0), offered);
        }
    }
}

// §§69, 76.8 and 195.2. Defending a struck ally doesn't remove protection.
// Even a zero share sees Smoldering Hollow unless the unit ignores sites.
#[test]
fn a_protected_defender_ignores_both_free_city_and_the_hollow() {
    for protected in [false, true] {
        for share in 0..=3 {
            let mut state = free_city_with_hollow(true);
            let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
            let guard = minion(&mut state, "Amazon Warriors", 1, 7);
            site_protection(&mut state, guard, protected.then_some("Key to the City"));
            act(
                &mut state,
                0,
                Action::SiteAttack {
                    at: surface(7),
                    target_id,
                },
            );
            let units = 1 << state.unit_index(guard).unwrap();
            act(&mut state, 1, Action::Defend { units });
            act(&mut state, 1, Action::StayInFight { stay: true });
            let (id, amount) = if share == 0 {
                (target_id, 3)
            } else {
                (guard, share)
            };
            act(
                &mut state,
                0,
                Action::AllocateDamage {
                    target_id: id,
                    amount,
                },
            );
            assert_eq!(get(&state, target_id).damage, 4 - share);
            assert_eq!(
                get(&state, guard).damage,
                if protected { 0 } else { 1 + share }
            );
        }
    }
}

// §§69.5–6 and 195.2. A redirected strike retains its source. When
// Sir Gawain ignores sites, the strike cannot damage him or consume Ward.
#[test]
fn a_redirected_site_strike_checks_the_final_recipients_site_protection() {
    for hollow in [false, true] {
        for ward in [false, true] {
            for protection in [None, Some("Key to the City"), Some("Highgate Guide")] {
                let mut state = free_city_with_hollow(hollow);
                let target_id = minion(&mut state, "Amazon Warriors", 1, 7);
                let knight = minion(&mut state, "Sir Gawain", 1, 12);
                get_mut(&mut state, knight).tapped = true;
                get_mut(&mut state, knight).ward = ward;
                site_protection(&mut state, knight, protection);
                act(
                    &mut state,
                    0,
                    Action::SiteAttack {
                        at: surface(7),
                        target_id,
                    },
                );
                assert!(!state.has_pending_response());
                assert_eq!(get(&state, target_id).damage, 0);
                let protected = protection.is_some();
                let expected = if protected || ward {
                    0
                } else {
                    3 + i16::from(hollow)
                };
                assert_eq!(
                    get(&state, knight).damage,
                    expected,
                    "{protection:?}, hollow {hollow}, Ward {ward}"
                );
                assert_eq!(get(&state, knight).ward, protected && ward);
            }
        }
    }
}
