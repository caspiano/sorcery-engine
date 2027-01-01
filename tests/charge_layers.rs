use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    query::{View, validate_world},
};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, AttackTarget, DeckSpec, Picks, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            0..=4 => "Spire",
            10..=14 => "Wasteland",
            _ => "Valley",
        };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    for (player, sq) in [5, 19].into_iter().enumerate() {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = sq;
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn summon(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, player, sq, region).unwrap()
}

fn has_charge(state: &GameState, id: u16) -> bool {
    state.unit_keywords(unit(state, id)).has(Keywords::CHARGE)
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn cast_minion(state: &mut GameState, name: &str, sq: u8, registry: &StaticScriptRegistry) -> u16 {
    state.players[0].hand.push(card(name));
    act(
        state,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
        registry,
    );
    state
        .units
        .iter()
        .find(|unit| unit.card == card(name))
        .unwrap()
        .id
}

fn cast_horn(state: &mut GameState, registry: &StaticScriptRegistry) {
    state.players[0].hand.push(card("Horn of Caerleon"));
    act(
        state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 5,
            region: Region::Surface,
        },
        registry,
    );
}

#[test]
fn horn_of_caerleon_gets_a_new_minion_moving_and_it_finishes_its_attack_out_of_range() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let recruit = cast_minion(&mut state, "Field Laborers", 6, &registry);
    let rival = summon(&mut state, "Lumbering Giant", 1, 6, Region::Surface);
    let below = summon(&mut state, "Barrow Wight", 0, 6, Region::Underground);
    let target = summon(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    for id in [rival, target] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].tapped = true;
    }

    let movement = Action::MoveUnit {
        unit_id: recruit,
        dest: surface(7),
    };
    assert!(!expand_actions_with(&state, 0, &registry).contains(&movement));
    cast_horn(&mut state, &registry);
    assert!(has_charge(&state, recruit));
    assert!(has_charge(&state, rival));
    assert!(!has_charge(&state, below));
    assert!(!has_charge(&state, state.players[0].avatar_unit_id));

    act(&mut state, 0, movement, &registry);
    assert!(!has_charge(&state, recruit));
    act(
        &mut state,
        0,
        Action::ChooseMoveAttack {
            attacker_id: recruit,
            target: Some(AttackTarget::Unit(target)),
        },
        &registry,
    );
    let pass_defense = Action::Defend { units: Picks::NONE };
    if expand_actions_with(&state, 1, &registry).contains(&pass_defense) {
        act(&mut state, 1, pass_defense, &registry);
    }
    assert!(state.unit_index(target).is_none());
    assert_eq!(unit(&state, recruit).sq, 7);
}

#[test]
fn rebecks_and_the_wild_hunt_grant_charge_to_their_printed_minion_groups() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let giant = summon(&mut state, "Lumbering Giant", 0, 7, Region::Surface);
    let opposing_giant = summon(&mut state, "Lumbering Giant", 1, 7, Region::Surface);
    let spirit = summon(&mut state, "Cloud Spirit", 0, 7, Region::Surface);
    let faerie = summon(&mut state, "Bluecap Knockers", 1, 7, Region::Surface);
    let mortal = summon(&mut state, "Field Laborers", 0, 7, Region::Surface);
    let rebecks = cast_minion(&mut state, "Rebecks", 6, &registry);
    assert!(has_charge(&state, rebecks));
    assert!(has_charge(&state, giant));
    assert!(!has_charge(&state, opposing_giant));
    assert!(!has_charge(&state, spirit));

    let hunt = cast_minion(&mut state, "The Wild Hunt", 8, &registry);
    assert!(
        state
            .unit_keywords(unit(&state, hunt))
            .has(Keywords::AIRBORNE)
    );
    assert!(!has_charge(&state, hunt));
    assert!(has_charge(&state, spirit));
    assert!(has_charge(&state, faerie));
    assert!(!has_charge(&state, mortal));

    let slot = state.unit_index(rebecks).unwrap();
    state.units[slot].silenced = true;
    assert!(!has_charge(&state, giant));
    act(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: spirit,
            dest: surface(2),
        },
        &registry,
    );
    assert_eq!(unit(&state, spirit).sq, 2);
}

#[test]
fn pebbled_paths_shuts_off_granted_and_printed_charge_only_atop_nearby_sites() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let recruit = cast_minion(&mut state, "Field Laborers", 6, &registry);
    let printed = summon(&mut state, "Highland Clansmen", 1, 6, Region::Surface);
    let below = summon(&mut state, "Barrow Wight", 0, 6, Region::Underground);
    let slot = state.unit_index(below).unwrap();
    state.units[slot].extra_keywords.0 |= Keywords::CHARGE;
    cast_horn(&mut state, &registry);
    assert!(has_charge(&state, recruit));
    assert!(has_charge(&state, printed));

    state.sites[11] = None;
    state.players[0].hand.push(card("Pebbled Paths"));
    act(
        &mut state,
        0,
        Action::AvatarPlaySite {
            hand_idx: 0,
            sq: 11,
        },
        &registry,
    );
    assert!(!has_charge(&state, recruit));
    assert!(!has_charge(&state, printed));
    assert!(has_charge(&state, below));
    let movement = Action::MoveUnit {
        unit_id: recruit,
        dest: surface(7),
    };
    assert!(!expand_actions_with(&state, 0, &registry).contains(&movement));
    assert!(
        apply_action_with::<false, _>(&mut state, 0, movement, &registry, &mut vec![]).is_err()
    );

    state.sites[11].as_mut().unwrap().silenced = true;
    assert!(has_charge(&state, recruit));
    assert!(has_charge(&state, printed));
    assert!(expand_actions_with(&state, 0, &registry).contains(&movement));
}
