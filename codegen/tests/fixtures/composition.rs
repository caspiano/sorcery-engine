
#[test]
fn composed_card() {
    let mut state = realm();
    let ally = token(&mut state, "Foot Soldier", 0, 6);
    let power = |s: &GameState| s.unit_power(&unit(s, ally));
    assert_eq!(power(&state), 1);
    let atlas = state.players[0].atlas.len();
    let source = cast_minion(&mut state, 0, "House Arn Bannerman", 7);
    assert_eq!(state.players[0].atlas.len(), atlas - 1);
    assert_eq!(state.players[0].hand, vec![card("Valley")]);
    assert_eq!(power(&state), 2);

    state.players[1].spellbook.push(card("Apprentice Wizard"));
    end_turn(&mut state, 0);
    let wizard = state.units.iter().find(|u| u.card == card("Apprentice Wizard")).unwrap();
    assert_eq!((wizard.owner, wizard.controller, wizard.sq), (1, 0, 7));
    assert_eq!(state.players[0].hand, vec![card("Valley"), card("Foot Soldier")]);

    let spells = state.players[0].spellbook.len();
    kill_unit_id(&mut state, source);
    settle(&mut state);
    assert!(!alive(&state, source));
    assert_eq!(power(&state), 1);
    assert_eq!(state.players[0].spellbook.len(), spells - 1);
    assert_eq!(state.players[0].hand.len(), 3);
}

#[test]
fn composed_card_bottoms_magic_without_summoning() {
    let mut state = realm();
    cast_minion(&mut state, 0, "House Arn Bannerman", 7);
    let magic = card("Lightning Bolt");
    state.players[1].spellbook.push(magic);
    let before = state.players[1].spellbook.len();
    let units = state.units.len();
    end_turn(&mut state, 0);
    assert_eq!(state.players[1].spellbook.len(), before);
    assert_eq!(state.players[1].spellbook[0], magic);
    assert_eq!(state.units.len(), units);
    assert_eq!(state.players[0].hand, vec![card("Valley")]);
}

#[test]
fn composed_card_schedules_control_by_power_in_both_clause_orders() {
    for name in ["Bosk Troll", "Brown Bears"] {
        for source_first in [false, true] {
            let mut state = realm();
            let early = source_first.then(|| token(&mut state, name, 0, 6));
            let ally = token(&mut state, "Foot Soldier", 0, 7);
            let enemy = token(&mut state, "Skeleton", 1, 7);
            let strong = token(&mut state, "Serava Townsfolk", 1, 7);
            let source = early.unwrap_or_else(|| token(&mut state, name, 0, 6));
            let stats = |s: &GameState, id| {
                let u = unit(s, id);
                (u.owner, u.controller, s.unit_power(&u))
            };
            for _ in 0..3 {
                settle(&mut state);
                assert_eq!(stats(&state, ally), (0, 0, 2));
                assert_eq!(stats(&state, enemy), (1, 0, 1));
                assert_eq!(stats(&state, strong), (1, 1, 2));
            }
            kill_unit_id(&mut state, source);
            settle(&mut state);
            assert_eq!(stats(&state, ally), (0, 0, 1));
            assert_eq!(stats(&state, enemy), (1, 1, 1));
        }
    }
}

#[test]
fn composed_card_rest_excludes_declined_minions() {
    let mut state = realm();
    token(&mut state, "Autumn Unicorn", 0, 7);
    let mut magic = state.clone();
    magic.players[1].spellbook.push(card("Lightning Bolt"));
    end_turn(&mut magic, 0);
    assert_eq!(magic.players[1].spellbook[0], card("Lightning Bolt"));

    state.players[1].spellbook.push(card("Apprentice Wizard"));
    let before = state.players[1].spellbook.clone();
    end_turn(&mut state, 0);
    let decline = Action::ChooseEntity { entity_id: None };
    let choices = state.actions(sorcery_engine::session::Player::P0);
    assert!(choices.contains(&decline));
    let accept = choices.into_iter().find(|a| {
        matches!(a, Action::ChooseEntity { entity_id: Some(_) })
    }).unwrap();
    let mut accepted = state.clone();
    accepted.apply(sorcery_engine::session::Player::P0, accept).unwrap();
    let wizard = accepted.units.iter().find(|u| u.card == card("Apprentice Wizard")).unwrap();
    assert_eq!((wizard.owner, wizard.controller, wizard.sq), (1, 0, 7));
    state.apply(sorcery_engine::session::Player::P0, decline).unwrap();
    assert_eq!(state.players[1].spellbook, before);
    assert!(state.units.iter().all(|u| u.card != card("Apprentice Wizard")));
}

#[test]
fn composed_card_union_matches_each_reveal_once() {
    use sorcery_engine::{ongoing::nearby, reveal::*, tribes::{Beast, Undead}};
    let rule = reveal_top(Opponent).matching(Undead | Beast, SummonHere).rest(Bottom);
    assert_eq!(card("Snow Leopard").end_reveal(), Some(rule));
    assert_eq!(rule, reveal_top(Opponent).matching(Beast | Undead | Beast, SummonHere).rest(Bottom));
    let selector = nearby().matching(Undead | Beast);
    for (name, matches) in [
        ("Ghoul", true), ("Brown Bears", true), ("Wild Boars", true),
        ("Serava Townsfolk", false), ("Lightning Bolt", false),
    ] {
        let mut state = realm();
        token(&mut state, "Snow Leopard", 0, 7);
        let top = card(name);
        assert_eq!(selector.accepts_printed(top), matches);
        assert_eq!(rule.matches(top), matches);
        let dual = name == "Wild Boars";
        let non_undead = matches!(name, "Brown Bears" | "Serava Townsfolk");
        for (filter, expected) in [
            (Undead & Beast, dual),
            (!Undead, non_undead),
            (!(Undead | Beast), name == "Serava Townsfolk"),
            ((Undead | Beast) & Beast, dual || name == "Brown Bears"),
        ] {
            assert_eq!(nearby().matching(filter).accepts_printed(top), expected, "{name}");
            assert_eq!(reveal_top(Opponent).matching(filter, SummonHere).matches(top), expected, "{name}");
        }
        state.players[1].spellbook.push(top);
        let before = state.players[1].spellbook.len();
        end_turn(&mut state, 0);
        let arrivals: Vec<_> = state.units.iter().filter(|u| u.card == top).collect();
        assert_eq!(arrivals.len(), usize::from(matches), "{name}");
        assert_eq!(state.players[1].spellbook.len(), before - usize::from(matches));
        if matches {
            let u = arrivals[0];
            assert_eq!((u.owner, u.controller, u.sq), (1, 0, 7));
        } else {
            assert_eq!(state.players[1].spellbook[0], top);
        }
    }
}

#[test]
fn composed_card_intersection_and_negation_partition_reveals() {
    for (source, expected) in [
        ("Amazon Warriors", [false, false, true, false, false]),
        ("Ogre Goons", [false, true, false, true, false]),
        ("Swamp Buffalo", [false, false, false, true, false]),
    ] {
        let spells = ["Ghoul", "Brown Bears", "Wild Boars", "Serava Townsfolk", "Lightning Bolt"];
        for (name, summon) in spells.into_iter().zip(expected) {
            let mut state = realm();
            token(&mut state, source, 0, 7);
            let top = card(name);
            state.players[1].spellbook.push(top);
            let before = state.players[1].spellbook.len();
            end_turn(&mut state, 0);
            let arrivals = state.units.iter().filter(|u| u.card == top).count();
            assert_eq!(arrivals, usize::from(summon), "{source} revealed {name}");
            assert_eq!(state.players[1].spellbook.len(), before - arrivals);
            if !summon {
                assert_eq!(state.players[1].spellbook[0], top);
            }
        }
    }
}

#[test]
fn composed_card_site_transform_uses_clause_for_tribe_cost_and_rubble() {
    let mut state = realm();
    let sq = 4;
    let action = Action::TransformSite { sq };
    for air in [9, 14, 15] {
        state.sites[air] = None;
    }
    assert_eq!(state.thresholds_of(0).air, 0);
    assert!(!actions(&state, 0).contains(&action));
    assert!(apply(&mut state, 0, action).is_err());
    state.sites[9] = Some(Site::played(card("Spire"), 0, 9));
    assert_eq!(state.thresholds_of(0).air, 1);
    let before = state.thresholds_of(0);
    let beast = token(&mut state, "Brown Bears", 0, 6);
    assert!(actions(&state, 0).contains(&action));
    apply(&mut state, 0, action).unwrap();
    let awakened = state.units.last().unwrap();
    assert_eq!(awakened.card, card("Steppe"));
    assert_eq!(awakened.minion_types(), unit(&state, beast).minion_types());
    assert_eq!(state.thresholds_of(0), before);
    let rubble = state.sites[usize::from(sq)].unwrap();
    assert!(rubble.is_rubble && rubble.flooded_at.is_some());
}

#[test]
fn composed_card_bearer_discount_validates_before_sacrifice() {
    let mut state = realm();
    for sq in [4, 5, 10] {
        state.sites[sq] = None;
    }
    let caster = state.players[0].avatar_unit_id;
    let base = state.movement_range(&unit(&state, caster));
    let source = "Seven-League Boots";
    sorcery_engine::effects::conjure_artifact_for(&mut state, source, 0, 0, Region::Surface, Some(caster));
    let id = state.artifacts.last().unwrap().id;
    let activate = |ability_idx| Action::ActivateAbility {
        source_id: id,
        ability: Activation::Printed { slot: ability_idx, target_sq: None, target_unit: None },
    };
    state.players[0].hand = vec![card("Incinerate"); 2];
    token(&mut state, "Brown Bears", 1, 1);
    set_mana(&mut state, 0, 2);
    let cast = Action::CastMagic { hand_idx: 0, caster_id: caster, target_sq: Some(1), target_unit: None };
    assert!(!actions(&state, 0).contains(&cast));
    assert!(actions(&state, 0).contains(&activate(0)));
    assert!(apply(&mut state, 0, activate(1)).is_err());
    assert_eq!(state.artifacts.last().unwrap().id, id);
    assert_eq!(state.movement_range(&unit(&state, caster)), base + 4);
    apply(&mut state, 0, activate(0)).unwrap();
    assert_eq!(state.movement_range(&unit(&state, caster)), base);
    assert!(state.players[0].cemetery.contains(&card(source)));
    assert!(!actions(&state, 0).contains(&cast));
    set_mana(&mut state, 0, 3);
    assert!(actions(&state, 0).contains(&cast));
    apply(&mut state, 0, cast).unwrap();
    assert_eq!(state.available_mana(0), 0);
    set_mana(&mut state, 0, 5);
    token(&mut state, "Brown Bears", 1, 1);
    assert!(!actions(&state, 0).contains(&cast));
}

#[test]
fn composed_card_reveals_only_the_declared_window_and_summons_the_named_minion() {
    let mut state = realm();
    let source = token(&mut state, "Autumn Unicorn", 0, 6);
    let soldier = card("Foot Soldier");
    let spell = card("Lightning Bolt");
    // The last card is the top. One matching copy lies just outside the window.
    state.players[0].spellbook.clear();
    state.players[0].spellbook.extend([soldier, soldier, spell, soldier]);
    kill_unit_id(&mut state, source);
    settle(&mut state);
    let arrived: Vec<_> = state.units.iter().filter(|u| u.card == soldier)
        .map(|u| (u.controller, u.sq, u.region)).collect();
    assert_eq!(arrived, [(0, 6, Region::Surface); 2]);
    assert_eq!(state.players[0].spellbook.as_slice(), [spell, soldier]);
}

#[test]
fn composed_card_scopes_the_condition_to_the_second_step() {
    for blocked in [false, true] {
        let mut state = realm();
        let source = token(&mut state, "Penitent Knight", 0, 6);
        let ally = token(&mut state, "Foot Soldier", 0, 6);
        let adjacent = token(&mut state, "Foot Soldier", 0, 7);
        for id in [ally, adjacent] {
            unit_mut(&mut state, id).tapped = true;
        }
        if blocked {
            token(&mut state, "Foot Soldier", 1, 5);
        }
        end_turn(&mut state, 0);
        assert!(!unit(&state, ally).tapped);
        assert!(unit(&state, adjacent).tapped);
        assert_eq!(unit(&state, source).stealth, !blocked);
    }
}

#[test]
fn composed_card_aura_keeps_its_effect_until_the_declared_expiry() {
    let mut state = realm();
    let victim = token(&mut state, "Hounds of Ondaros", 0, 7);
    state.players[0].hand = vec![card("Entangle Terrain")];
    apply(&mut state, 0, Action::CastAura { hand_idx: 0, anchor_sq: 6 }).unwrap();
    assert!(state.unit_keywords(&unit(&state, victim)).has(Keywords::IMMOBILE));
    end_turn(&mut state, 0);
    assert!(state.auras.is_empty());
    assert!(!state.unit_keywords(&unit(&state, victim)).has(Keywords::IMMOBILE));
    assert!(state.unit_keywords(&unit(&state, victim)).has(Keywords::AIRBORNE));
}

#[test]
fn composed_card_damage_leaves_the_declared_token() {
    use sorcery_engine::effects::{deal_damage_from_effect, EffectCtx};
    for name in ["Army of the Dead", "Penitent Knight"] {
        let mut state = realm();
        let source = token(&mut state, name, 0, 6);
        let ctx = EffectCtx {
            source_card: card("Zap!"), source_unit: None, controller: 1,
            sq: 6, region: Region::Surface, target_unit: Some(source), target_sq: None,
        };
        let before = state.units.len();
        deal_damage_from_effect(&mut state, &ctx, [(source, 1)]);
        assert_eq!(state.units.len(), before + 1);
        let created = state.units.last().unwrap();
        assert_eq!((created.card, created.controller, created.sq), (card("Foot Soldier"), 0, 6));
        let id = created.id;
        unit_mut(&mut state, id).tapped = true;
        end_turn(&mut state, 0);
        let untaps = name == "Penitent Knight";
        assert_eq!(!unit(&state, id).tapped, untaps);
        assert_eq!(unit(&state, source).stealth, untaps);
    }
}

#[test]
fn composed_card_entry_grants_and_draw_respect_silence_in_both_orders() {
    // Both synthetic bearers are Evil. Redemption makes Ward eligible without
    // changing Stealth, Lance or the independently ordered Genesis draw.
    for name in ["Hellhounds", "Ghoul"] {
        for (early, redeemed) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut state = realm();
            if redeemed {
                token(&mut state, "Saint of Redemption", 0, 18);
            }
            let source = early.then(|| token(&mut state, "Sisters of Silence", 1, 8));
            let atlas = state.players[0].atlas.len();
            let id = cast_minion(&mut state, 0, name, 7);
            let source = source.unwrap_or_else(|| token(&mut state, "Sisters of Silence", 1, 8));
            for removed in [false, true] {
                if removed {
                    sorcery_engine::effects::banish_minion(&mut state, source, false);
                    settle(&mut state);
                }
                let u = unit(&state, id);
                assert_eq!(u.silenced, !removed, "{name}");
                assert_eq!(u.ward, redeemed && !early, "{name}: redeemed={redeemed}, early={early}");
                assert_eq!(u.stealth, !early, "{name}");
                let lances = state.artifacts.iter()
                    .filter(|a| a.card == card("Lance") && a.carried_by == Some(id))
                    .count();
                assert_eq!(lances, if early { 0 } else { 3 }, "{name}");
                assert_eq!(state.players[0].atlas.len(), atlas - usize::from(!early), "{name}");
            }
        }
    }
}

#[test]
fn composed_card_aim_and_entry_effects_follow_the_clauses_in_either_order() {
    for name in ["Hellhounds", "Ghoul"] {
        let mut state = realm();
        let target = token(&mut state, "Brown Bears", 1, 8);
        let before = state.players[0].atlas.len();
        let source = cast_minion(&mut state, 0, name, 7);
        let shoot = Action::ActivateAbility {
            source_id: source,
            ability: Activation::Aim(sorcery_engine::grid::CardinalDirection::East),
        };
        assert!(unit(&state, source).stealth);
        assert_eq!(state.players[0].atlas.len(), before - 1);
        assert!(actions(&state, 0).contains(&shoot));
        apply(&mut state, 0, shoot).unwrap();
        assert!(!unit(&state, source).stealth);
        assert!(!unit(&state, source).tapped);
        assert_eq!(unit(&state, target).damage, 1);
        assert!(!actions(&state, 0).contains(&shoot));
    }
}
