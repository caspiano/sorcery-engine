use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![card("Bosk Troll"); 8],
        atlas: vec![card("Valley"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            1 | 2 => "Active Volcano",
            3 => "Spire",
            _ => "Valley",
        };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let index = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[index].sq = sq;
    }
    state
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<true, _>(state, player, action, registry, &mut Vec::<TraceHit>::new())
        .unwrap();
}

fn spawn(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, player, sq, region).unwrap()
}

fn ward(state: &mut GameState, id: u16) {
    let slot = state.unit_index(id).unwrap();
    state.units[slot].ward = true;
}

fn prevent_with_ward(unit_id: u16) -> Action {
    Action::ChooseDamagePrevention {
        unit_id,
        effect: DamagePrevention::Ward,
    }
}

#[test]
fn projectile_spells_choose_their_aim_after_payment() {
    let registry = StaticScriptRegistry::build();
    for name in [
        "Arcane Barrage", "Ball Lightning", "Fireball", "Firebolts", "Frostbolt",
        "Ghostfire", "Heat Ray", "Ice Lance", "Ice Shards", "Magic Missiles",
    ] {
        let mut state = realm();
        for (sq, site) in state.sites.iter_mut().enumerate() {
            let source = ["Active Volcano", "Spire", "Stream", "Valley"][sq % 4];
            *site = Some(Site::played(card(source), 0, sq as u8));
        }
        state.players[0].hand = vec![card(name)];
        let caster_id = state.players[0].avatar_unit_id;
        let cast = |target_sq, target_unit| Action::CastMagic {
            hand_idx: 0, caster_id, target_sq, target_unit,
        };
        let legal = if name == "Arcane Barrage" {
            Action::CastMagicWithX { hand_idx: 0, caster_id, x: 1 }
        } else {
            cast(None, None)
        };
        let offers = expand_actions_with(&state, 0, &registry);
        assert!(offers.contains(&legal), "{name}");
        let mana = state.available_mana(0);
        for invalid in [cast(Some(0), None), cast(None, Some(caster_id))] {
            assert!(!offers.contains(&invalid), "{name}");
            assert!(apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![]).is_err(), "{name}");
            assert_eq!(state.available_mana(0), mana, "{name}");
            assert_eq!(state.players[0].hand.as_slice(), &[card(name)]);
        }
        let mut trace = vec![];
        apply_action_with::<true, _>(&mut state, 0, legal, &registry, &mut trace).unwrap();
        assert!(state.players[0].hand.is_empty(), "{name}");
        assert!(state.available_mana(0) < mana, "{name}");
        assert_eq!(trace.iter().filter(|hit| hit.card == card(name)).count(), 1, "{name}");
        let directions = expand_actions_with(&state, 0, &registry);
        assert!(!directions.is_empty(), "{name}");
        assert!(directions.iter().all(|action| matches!(action,
            Action::ChooseDirection { .. }
        )), "{name}: {directions:?}");
    }
}

#[test]
fn printed_target_damage_binds_a_nearby_minion_and_trial_allows_an_ordinary_ally() {
    let registry = StaticScriptRegistry::build();
    for spell in ["Immolation", "Trial by Fire"] {
        let mut state = realm();
        let avatar = state.players[0].avatar_unit_id;
        let avatar_slot = state.unit_index(avatar).unwrap();
        state.units[avatar_slot].sq = 6;
        let ally = spawn(&mut state, "Bosk Troll", 0, 11, Region::Surface);
        let turtle = spawn(&mut state, "Tufted Turtles", 0, 12, Region::Surface);
        let far = spawn(&mut state, "Bosk Troll", 1, 14, Region::Surface);
        let enemy_avatar = state.players[1].avatar_unit_id;
        let enemy_slot = state.unit_index(enemy_avatar).unwrap();
        state.units[enemy_slot].sq = 7;
        ward(&mut state, turtle);
        state.players[0].hand = vec![card(spell)];
        let cast = |caster_id, target_unit| Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit,
        };
        let offers = expand_actions_with(&state, 0, &registry);
        assert!(offers.contains(&cast(avatar, Some(turtle))));
        assert_eq!(
            offers.contains(&cast(ally, Some(turtle))),
            spell == "Trial by Fire"
        );
        if spell == "Immolation" {
            let mana = state.available_mana(0);
            let denied = cast(ally, Some(turtle));
            assert!(apply_action_with::<false, _>(&mut state, 0, denied, &registry, &mut vec![]).is_err());
            assert_eq!(state.available_mana(0), mana);
            assert_eq!(state.players[0].hand.as_slice(), &[card(spell)]);
            assert_eq!(expand_actions_with(&state, 0, &registry), offers);
        }
        for invalid in [
            cast(avatar, Some(enemy_avatar)),
            cast(avatar, None),
            cast(avatar, Some(far)),
            cast(enemy_avatar, Some(turtle)),
        ] {
            assert!(!offers.contains(&invalid));
            assert!(
                apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![])
                    .is_err()
            );
        }
        let caster = if spell == "Trial by Fire" {
            ally
        } else {
            avatar
        };
        let mut opposing_ward = state.clone();
        let turtle_slot = opposing_ward.unit_index(turtle).unwrap();
        opposing_ward.units[turtle_slot].controller = 1;
        act(&mut opposing_ward, &registry, cast(caster, Some(turtle)));
        assert!(!opposing_ward.has_pending_response());
        assert_eq!(opposing_ward.units[turtle_slot].damage, 0);
        assert!(!opposing_ward.units[turtle_slot].ward);
        assert_eq!(opposing_ward.players[0].cemetery.as_slice(), &[card(spell)]);
        act(&mut state, &registry, cast(caster, Some(turtle)));
        assert_eq!(state.action_player(), 0);
        assert!(state.players[0].cemetery.is_empty());
        let mut turtles = state.clone();
        act(
            &mut turtles,
            &registry,
            Action::ChooseDamagePrevention {
                unit_id: turtle,
                effect: DamagePrevention::Spend(PreventionKind::Printed),
            },
        );
        act(&mut state, &registry, prevent_with_ward(turtle));
        assert!(!state.units[state.unit_index(turtle).unwrap()].ward);
        assert_eq!(state.players[0].cemetery.as_slice(), &[card(spell)]);
        assert_eq!(turtles.players[0].cemetery.as_slice(), &[card(spell)]);
        let protected = &turtles.units[turtles.unit_index(turtle).unwrap()];
        assert_eq!(protected.damage, 0);
        assert!(protected.ward);
    }
}

#[test]
fn rain_of_arrows_waits_for_prevention_then_hits_both_sides_atop_sites() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[17] = None;
    let void = spawn(&mut state, "Hounds of Ondaros", 1, 17, Region::Void);
    let buried = spawn(&mut state, "Hounds of Ondaros", 1, 6, Region::Underground);
    let airborne = spawn(&mut state, "Desecrator Kite", 1, 9, Region::Surface);
    let ally = spawn(&mut state, "Foot Soldier", 0, 8, Region::Surface);
    let turtle = spawn(&mut state, "Tufted Turtles", 1, 12, Region::Surface);
    ward(&mut state, turtle);
    state.players[0].hand = vec![card("Rain of Arrows")];
    let caster_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        &registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.unit_index(airborne).is_some() && state.unit_index(ally).is_some());
    #[cfg(feature = "ecs-replay")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let frame = &snapshot["program_damage"]["frame"];
        assert_eq!(frame["pc"], 1);
        assert_eq!(frame["final_owner"], 0);
        assert!(
            frame["id"]
                .as_str()
                .is_some_and(|id| id.parse::<u64>().is_ok())
        );
    }
    act(&mut state, &registry, prevent_with_ward(turtle));
    assert!(state.unit_index(airborne).is_none() && state.unit_index(ally).is_none());
    for survivor in [void, buried, turtle] {
        assert_eq!(state.units[state.unit_index(survivor).unwrap()].damage, 0);
    }
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Rain of Arrows")]
    );
}

#[test]
fn printed_site_damage_uses_site_control_and_ward_without_a_death_blow() {
    let registry = StaticScriptRegistry::build();
    for (source, amount, region) in [
        ("Corruptor Freak", 2, Region::Surface),
        ("Desecrator Kite", 1, Region::Surface),
        ("Grief Larvae", 1, Region::Underground),
    ] {
        let mut state = realm();
        state.sites[6].as_mut().unwrap().controller = 1;
        spawn(&mut state, source, 0, 6, region);
        let mut warded = state.clone();
        warded.sites[6].as_mut().unwrap().ward = true;
        let mut at_door = state.clone();
        let avatar_slot = at_door
            .unit_index(at_door.players[1].avatar_unit_id)
            .unwrap();
        at_door.units[avatar_slot].life = 0;
        at_door.units[avatar_slot].deaths_door = true;
        act(&mut state, &registry, Action::EndTurn);
        act(&mut warded, &registry, Action::EndTurn);
        act(&mut at_door, &registry, Action::EndTurn);
        assert_eq!(state.avatar_of(1).unwrap().life, 20 - amount);
        assert_eq!(state.avatar_of(0).unwrap().life, 20);
        assert_eq!(warded.avatar_of(1).unwrap().life, 20);
        assert!(!warded.sites[6].unwrap().ward);
        assert_eq!(at_door.winner, None);
    }
}

#[test]
fn infernal_legion_waits_for_damage_choices_before_the_next_end_trigger() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let legion = spawn(&mut state, "Infernal Legion", 0, 6, Region::Surface);
    let on_source = spawn(&mut state, "Foot Soldier", 1, 6, Region::Surface);
    let adjacent = spawn(&mut state, "Foot Soldier", 0, 11, Region::Surface);
    let diagonal = spawn(&mut state, "Foot Soldier", 1, 12, Region::Surface);
    let turtle = spawn(&mut state, "Tufted Turtles", 1, 7, Region::Surface);
    let underground = spawn(&mut state, "Hounds of Ondaros", 1, 7, Region::Underground);
    ward(&mut state, turtle);
    state.sites[17].as_mut().unwrap().controller = 1;
    spawn(&mut state, "Corruptor Freak", 0, 17, Region::Surface);
    act(&mut state, &registry, Action::EndTurn);
    act(
        &mut state,
        &registry,
        Action::OrderEndTrigger { source_id: legion },
    );
    assert_eq!(state.active_player, 0);
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert!(state.unit_index(adjacent).is_some());
    assert!(state.unit_index(on_source).is_some());
    act(&mut state, &registry, prevent_with_ward(turtle));
    assert_eq!(state.active_player, 1);
    assert_eq!(state.avatar_of(1).unwrap().life, 18);
    assert!(state.unit_index(adjacent).is_none());
    assert!(state.unit_index(on_source).is_none());
    for survivor in [legion, diagonal, turtle, underground] {
        assert!(state.unit_index(survivor).is_some());
    }
}

#[test]
fn redbreast_robin_hits_other_units_at_its_location_through_shared_prevention() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let robin = spawn(&mut state, "Redbreast Robin", 0, 6, Region::Surface);
    let robin_slot = state.unit_index(robin).unwrap();
    state.units[robin_slot].stealth = true;
    let casualty = spawn(&mut state, "Foot Soldier", 0, 6, Region::Surface);
    let elsewhere = spawn(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    let turtle = spawn(&mut state, "Tufted Turtles", 1, 6, Region::Surface);
    ward(&mut state, turtle);
    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.action_player(), 1);
    assert!(state.unit_index(casualty).is_some());
    assert!(state.units[state.unit_index(robin).unwrap()].stealth);
    act(&mut state, &registry, prevent_with_ward(turtle));
    assert!(state.unit_index(casualty).is_none());
    assert!(state.unit_index(robin).is_some() && state.unit_index(elsewhere).is_some());
    assert!(!state.units[state.unit_index(robin).unwrap()].stealth);
}
