use super::*;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::effects::{HookKind, TraceHit, conjure_artifact_for};
use sorcery_engine::engine::{CardinalDirection, apply_action_with};

fn traced(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    assert!(state.actions(player).contains(&action), "{action:?}");
    let mut trace = vec![];
    apply_action_with::<true, _>(
        state,
        player,
        action,
        &StaticScriptRegistry::build(),
        &mut trace,
    )
    .unwrap();
    trace
}

fn ring(state: &mut GameState) {
    let caster = state.players[0].avatar_unit_id;
    let sq = unit(state, caster).sq;
    conjure_artifact_for(
        state,
        "Ring of Morrigan",
        0,
        sq,
        Region::Surface,
        Some(caster),
    );
}

// Codex, Target. Backstab has two targets. The Ring cannot interrupt
// until both have been declared. Its trigger can remove the second,
// without allowing the caster to substitute another tapped victim.
#[test]
fn backstab_declares_both_targets_before_the_ring_can_kill_one() {
    let mut state = realm();
    ring(&mut state);
    let mover = veteran(&mut state, "Bosk Troll", 0, 7);
    let doomed = veteran(&mut state, "Foot Soldier", 1, 6);
    let spare = veteran(&mut state, "Brown Bears", 1, 8);
    for id in [doomed, spare] {
        unit_mut(&mut state, id).tapped = true;
    }
    cast(&mut state, "Backstab", None, Some(mover));
    assert!(!state.actions(0).contains(&Action::ChooseTarget {
        target_id: Some(doomed)
    }));
    play(&mut state, Action::ChooseUnit { unit_id: doomed });
    play(
        &mut state,
        Action::ChooseTarget {
            target_id: Some(doomed),
        },
    );
    assert!(state.unit_index(doomed).is_none());
    assert_eq!(unit(&state, mover).sq, 7);
    assert_eq!(unit(&state, spare).damage, 0);
    assert!(!state.has_pending_response());
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Backstab")]);
}

// Vile Imp and Shrike Orchard trigger together. Both can target the
// same horse even though either effect alone would kill it. The second
// choice must be made while both horses are still present.
#[test]
fn simultaneous_targeted_triggers_bind_both_targets_before_either_resolves() {
    let mut state = realm();
    site(&mut state, "Shrike Orchard", 0, 7);
    let target = veteran(&mut state, "War Horse", 1, 6);
    let spare = veteran(&mut state, "War Horse", 1, 8);
    state.players[0].hand.push(card("Vile Imp"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let unit_id = state
        .units
        .iter()
        .find(|u| u.card == card("Vile Imp"))
        .unwrap()
        .id;
    let same_horse = Action::ChooseEntity {
        entity_id: Some(target),
    };
    for first in [
        Action::OrderGenesis { unit_id },
        Action::OrderSummonSite {
            unit_id,
            sq: 7,
            granted: false,
        },
    ] {
        let mut branch = state.clone();
        play(&mut branch, first);
        play(&mut branch, same_horse);
        assert!(
            branch.unit_index(target).is_some(),
            "resolved {first:?} before the other declaration"
        );
        play(&mut branch, same_horse);
        assert!(branch.unit_index(target).is_none());
        assert_eq!(unit(&branch, spare).damage, 0);
        assert!(!branch.has_pending_response());
    }
}

// Codex, New Events Interrupt the Storyline. Observe all four kinds of
// spells on both sides of the interrupting Ring of Morrigan trigger.
#[test]
fn a_cast_trigger_sees_the_spell_out_of_hand_before_any_destination_receives_it() {
    for name in [
        "Plumed Pegasus",
        "Sword and Shield",
        "Entangle Terrain",
        "Zap!",
    ] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        ring(&mut state);
        let target = veteran(&mut state, "Brown Bears", 1, 7);
        state.players[0].hand.push(card(name));
        let action = match name {
            "Plumed Pegasus" => Action::CastMinion {
                hand_idx: 0,
                sq: 8,
                region: Region::Surface,
            },
            "Sword and Shield" => Action::CastArtifact {
                hand_idx: 0,
                sq: 8,
                region: Region::Surface,
            },
            "Entangle Terrain" => Action::CastAura {
                hand_idx: 0,
                anchor_sq: 8,
            },
            "Zap!" => Action::CastMagic {
                hand_idx: 0,
                caster_id: state.players[0].avatar_unit_id,
                target_sq: Some(7),
                target_unit: Some(target),
            },
            _ => unreachable!(),
        };
        play(&mut state, action);
        let in_realm = |game: &GameState| {
            game.units.iter().any(|u| u.card == card(name))
                || game.artifacts.iter().any(|a| a.card == card(name))
                || game.auras.iter().any(|a| a.card == card(name))
        };
        assert!(state.players[0].hand.is_empty(), "{name}");
        assert!(!in_realm(&state), "{name}");
        assert!(state.players[0].cemetery.is_empty());
        assert_eq!(unit(&state, target).damage, 0);
        play(
            &mut state,
            Action::ChooseTarget {
                target_id: Some(target),
            },
        );
        assert_eq!(state.avatar_of(0).unwrap().life, 11, "{name}");
        assert_eq!(
            unit(&state, target).damage,
            if name == "Zap!" { 2 } else { 1 }
        );
        assert_eq!(in_realm(&state), name != "Zap!");
        assert_eq!(
            state.players[0].cemetery.contains(&card(name)),
            name == "Zap!"
        );
    }
}

// Codex, Splitting Events. A, R and I are consecutive locations in a
// single column. The caster chooses the ally when the spell resolves.
fn grapple_realm() -> (GameState, u16, u16) {
    let mut state = realm();
    let caravan = veteran(&mut state, "Azuridge Caravan", 0, 6);
    site(&mut state, "Summer River", 0, 11);
    let iseult = veteran(&mut state, "Lady Iseult", 1, 16);
    state.players[0].hand.push(card("Grapple Shot"));
    (state, caravan, iseult)
}

#[test]
fn grapple_shot_chooses_the_ally_only_after_cast_triggers() {
    let (mut state, caravan, _) = grapple_realm();
    ring(&mut state);
    let caster_id = state.players[0].avatar_unit_id;
    let offered: Vec<_> = state
        .actions(0)
        .into_iter()
        .filter(|a| matches!(a, Action::CastMagic { .. }))
        .collect();
    let spell = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    assert_eq!(offered, [spell], "Grapple Shot has no target");
    play(&mut state, spell);
    play(&mut state, Action::ChooseTarget { target_id: None });
    play(&mut state, Action::ChooseUnit { unit_id: caravan });
    assert!(state.actions(0).contains(&Action::ChooseDirection {
        direction: CardinalDirection::North
    }));
}

fn grapple_first_steps() -> (GameState, u16, u16) {
    let (mut state, caravan, iseult) = grapple_realm();
    let caster_id = state.players[0].avatar_unit_id;
    let spell = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    if state.actions(0).contains(&spell) {
        play(&mut state, spell);
        play(&mut state, Action::ChooseUnit { unit_id: caravan });
    } else {
        let cast = state.actions(0).into_iter().find(|action| matches!(action, Action::CastMagic { target_unit: Some(id), .. } if *id == caravan)).unwrap();
        play(&mut state, cast);
    }
    let trace = traced(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    );
    let visited: Vec<_> = trace
        .into_iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::ForcedStep { mover, to } if mover == caravan => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(visited, [surface(11), surface(16)]);
    assert_eq!(unit(&state, caravan).sq, 16);
    assert!(state.actions(0).contains(&Action::ChooseTarget {
        target_id: Some(iseult)
    }));
    (state, caravan, iseult)
}

#[test]
fn grapple_resolves_the_shot_then_the_two_steps_then_the_optional_strike() {
    let (state, _, iseult) = grapple_first_steps();
    for strike in [false, true] {
        let mut branch = state.clone();
        play(
            &mut branch,
            Action::ChooseTarget {
                target_id: strike.then_some(iseult),
            },
        );
        assert_eq!(branch.unit_index(iseult).is_none(), strike);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Grapple Shot")]
        );
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn a_magic_stays_on_the_storyline_until_its_last_choice_resolves() {
    let (state, _, _) = grapple_first_steps();
    assert!(!state.players[0].cemetery.contains(&card("Grapple Shot")));
}

// Codex, Simultaneous Triggers and Source is No Longer in the Realm.
// The active player chooses the order of the site's kill and the draw.
// The opponent's Curse resolves ahead of both and drowns the Wizard.
#[test]
fn the_opponents_curse_preempts_both_orders_of_the_pit_and_the_wizards_genesis() {
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    state.flood_site(6, 0);
    state.players[0].hand.push(card("Mariner's Curse"));
    play(
        &mut state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
    );
    state.auras[0].owner = 1;
    state.auras[0].controller = 1;
    state.players[0].hand.push(card("Apprentice Wizard"));
    let spells = state.players[0].spellbook.clone();
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let unit_id = state
        .units
        .iter()
        .find(|u| u.card == card("Apprentice Wizard"))
        .unwrap()
        .id;
    assert_eq!(state.action_player(), 0);
    for choice in [
        Action::OrderGenesis { unit_id },
        Action::OrderSummonSite {
            unit_id,
            sq: 6,
            granted: false,
        },
    ] {
        let mut branch = state.clone();
        let trace = traced(&mut branch, choice);
        assert!(branch.unit_index(unit_id).is_none());
        assert!(
            !trace
                .iter()
                .any(|hit| hit.hook_kind == HookKind::Genesis
                    && hit.card == card("Apprentice Wizard"))
        );
        assert_eq!(branch.players[0].spellbook, spells);
        assert_eq!(branch.players[1].hand, [card("Mariner's Curse")]);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Apprentice Wizard")]
        );
        assert!(!branch.has_pending_response());
    }
}

// Codex, Splitting Events. The current Druid erratum summons Tawny at
// the Avatar on the first turn. Play Red Desert there and target it.
#[test]
fn red_desert_damage_resolves_before_the_druid_summons_tawny() {
    let mut state = create_game_with_first([deck("Druid"), deck("Druid")], 17, 0);
    for seat in [0, 1] {
        state.apply(seat, Action::KeepHand).unwrap();
    }
    state.players[0].hand[0] = card("Red Desert");
    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 2 });
    let owl = |s: &GameState| s.units.iter().find(|u| u.card == card("Tawny")).copied();
    if state.has_pending_response() {
        assert!(owl(&state).is_none());
        play(
            &mut state,
            Action::ChooseSiteGenesisTarget {
                source_sq: 2,
                target_sq: 2,
            },
        );
    }
    let tawny = owl(&state).expect("Tawny survives Red Desert");
    assert_eq!((tawny.sq, tawny.damage), (2, 0));
}

#[test]
fn the_brothers_search_finishes_shuffling_before_the_second_entry_window() {
    use sorcery_engine::engine::SearchPick;
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    let knight = card("Brother Knight");
    let rest = [
        "Brown Bears",
        "Zap!",
        "Apprentice Wizard",
        "Blink",
        "Charge",
        "Bosk Troll",
        "Firebolts",
        "Bury",
    ]
    .map(card);
    state.players[0].spellbook = rest.into_iter().collect();
    state.players[0].spellbook.insert(3, knight);
    state.players[0].hand.push(knight);
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let first = state.units.iter().find(|u| u.card == knight).unwrap().id;
    play(&mut state, Action::OrderGenesis { unit_id: first });
    play(&mut state, Action::SearchSpellbook);
    play(
        &mut state,
        Action::ChooseFoundCard {
            card: Some(SearchPick::Spellbook(knight)),
        },
    );
    let second = state
        .units
        .iter()
        .find(|u| u.card == knight && u.id != first)
        .unwrap()
        .id;
    assert!(state.unit_index(first).is_some());
    assert!(
        state
            .actions(0)
            .contains(&Action::OrderGenesis { unit_id: second })
    );
    let deck = state.players[0].spellbook.clone();
    assert_ne!(deck.as_slice(), rest);
    assert_eq!(deck.len(), rest.len());
    assert!(rest.iter().all(|card| deck.contains(card)));
    play(
        &mut state,
        Action::OrderSummonSite {
            unit_id: second,
            sq: 6,
            granted: false,
        },
    );
    assert_eq!(state.players[0].spellbook, deck);
    assert!(state.unit_index(first).is_none());
    assert!(state.unit_index(second).is_none());
}

// A split event continues even if the source in the realm leaves it.
// Sacred Scarabs at the origin die to the first bolt and kill the caster.
#[test]
fn losing_the_caster_after_firing_does_not_cancel_the_remaining_bolts() {
    let mut state = realm();
    let caster_id = veteran(&mut state, "Apprentice Wizard", 0, 6);
    let scarabs = veteran(&mut state, "Sacred Scarabs", 1, 6);
    let next = veteran(&mut state, "Bosk Troll", 1, 7);
    state.players[0].hand.push(card("Firebolts"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_unit: None,
            target_sq: None,
        },
    );
    play(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    );
    assert!(state.unit_index(scarabs).is_none());
    assert!(state.unit_index(caster_id).is_none());
    assert_eq!(unit(&state, next).damage, 2);
    assert!(state.players[0].cemetery.contains(&card("Firebolts")));
}

// Codex, Simultaneous Effects. Destroying "everything" forms a single
// cohort. Neither Deathrite can run before the other has triggered.
#[test]
fn peasant_revolt_allows_both_deathrites_to_be_ordered_together() {
    for first in 0..2 {
        let mut state = realm();
        let ids =
            ["Maiden, Mother, Crone", "Midland Army"].map(|name| veteran(&mut state, name, 0, 6));
        cast(&mut state, "Peasant Revolt", None, None);
        for unit_id in ids {
            assert!(
                state
                    .actions(0)
                    .contains(&Action::OrderDeathrite { unit_id })
            );
        }
        assert_eq!(state.avatar_of(1).unwrap().life, 20);
        let soldiers = |game: &GameState| {
            game.units
                .iter()
                .filter(|u| u.card == card("Foot Soldier"))
                .count()
        };
        assert_eq!(soldiers(&state), 0);
        play(
            &mut state,
            Action::OrderDeathrite {
                unit_id: ids[first],
            },
        );
        assert_eq!(state.avatar_of(1).unwrap().life, 17);
        assert_eq!(soldiers(&state), 5);
        assert!(ids.iter().all(|&id| state.unit_index(id).is_none()));
    }
}
