use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection::North, Loc, Region, bit};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state.players[0].hand.push(card("Wall of Air"));
    state.gain_mana(0, 12);
    state
}

fn site_wall() -> Action {
    Action::CastBorderAura {
        hand_idx: 0,
        border: Border {
            square: 6,
            direction: North,
        },
    }
}

fn moves(unit_id: u16, sq: u8, region: Region) -> Action {
    Action::MoveUnit {
        unit_id,
        dest: Loc { sq, region },
    }
}

fn summon(state: &mut GameState, name: &str, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, 0, sq, region).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

#[track_caller]
fn commit(state: &mut GameState, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "missing {action:?}"
    );
    apply_action_with::<false, _>(state, 0, action, registry, &mut vec![]).unwrap();
}

#[track_caller]
fn reject(state: &GameState, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        !expand_actions_with(state, 0, registry).contains(&action),
        "unexpected {action:?}"
    );
    assert!(
        apply_action_with::<false, _>(&mut state.clone(), 0, action, registry, &mut vec![])
            .is_err()
    );
}

#[test]
fn wall_of_air_checks_effective_power_airborne_and_unit_type() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let weak = summon(&mut state, "Field Laborers", 11, Region::Surface);
    let split = summon(&mut state, "Brother Knight", 6, Region::Surface);
    let strong = summon(&mut state, "Bosk Troll", 6, Region::Surface);
    let airborne = summon(&mut state, "Plumed Pegasus", 6, Region::Surface);
    let subsurface = summon(&mut state, "Cave Trolls", 6, Region::Underground);
    let avatar = state.players[0].avatar_unit_id;
    let avatar_slot = state.unit_index(avatar).unwrap();
    state.units[avatar_slot].sq = 6;
    state.units[avatar_slot].tapped = false;
    let split_slot = state.unit_index(split).unwrap();
    let subsurface_slot = state.unit_index(subsurface).unwrap();
    state.units[subsurface_slot].power_mod = -1;

    reject(
        &state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
        &registry,
    );
    commit(&mut state, site_wall(), &registry);
    assert_eq!(state.auras[0].sq_mask, bit(6) | bit(11));
    reject(&state, moves(weak, 6, Region::Surface), &registry);
    reject(&state, moves(split, 11, Region::Surface), &registry);
    reject(&state, moves(airborne, 11, Region::Surface), &registry);
    commit(
        &mut state.clone(),
        moves(airborne, 12, Region::Surface),
        &registry,
    );
    commit(
        &mut state.clone(),
        moves(strong, 11, Region::Surface),
        &registry,
    );
    commit(
        &mut state.clone(),
        moves(avatar, 11, Region::Surface),
        &registry,
    );
    commit(
        &mut state.clone(),
        moves(subsurface, 11, Region::Underground),
        &registry,
    );

    state.units[split_slot].power_mod = 1;
    commit(&mut state, moves(split, 11, Region::Surface), &registry);
}

#[test]
fn wall_of_air_blocks_forced_traversal_while_teleport_skips_the_border() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let weak = summon(&mut state, "Field Laborers", 6, Region::Surface);
    let strong = summon(&mut state, "Bosk Troll", 6, Region::Surface);
    let airborne = summon(&mut state, "Plumed Pegasus", 6, Region::Surface);
    state.players[0]
        .hand
        .extend([card("Windblast"), card("Blink")]);
    let caster_id = state.players[0].avatar_unit_id;
    commit(&mut state, site_wall(), &registry);
    commit(
        &mut state,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Direction(North)),
        },
        &registry,
    );
    let square = |state: &GameState, id| state.units[state.unit_index(id).unwrap()].sq;
    assert_eq!(square(&state, weak), 6);
    assert_eq!(square(&state, airborne), 6);
    assert_eq!(square(&state, strong), 11);
    assert_eq!(state.auras[0].sq_mask, bit(11) | bit(16));

    let mut carried = realm();
    carried.players[0].hand.push(card("Blink"));
    let weak = summon(&mut carried, "Field Laborers", 6, Region::Surface);
    commit(&mut carried, site_wall(), &registry);
    commit(
        &mut carried,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &registry,
    );
    commit(
        &mut carried,
        Action::Teleport {
            unit_id: weak,
            dest: Loc {
                sq: 11,
                region: Region::Surface,
            },
        },
        &registry,
    );
    assert_eq!(square(&carried, weak), 11);
}

#[test]
fn wall_of_air_also_spans_a_site_to_void_border() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[11] = None;
    let leaving = summon(&mut state, "Wills-o'-the-Wisp", 6, Region::Surface);
    let arriving = summon(&mut state, "Wills-o'-the-Wisp", 11, Region::Void);
    let strong = summon(&mut state, "Headless Haunt", 6, Region::Surface);
    commit(&mut state, site_wall(), &registry);
    reject(&state, moves(leaving, 11, Region::Void), &registry);
    reject(&state, moves(arriving, 6, Region::Surface), &registry);
    commit(&mut state, moves(strong, 11, Region::Void), &registry);
}

#[test]
fn wall_of_air_leaves_a_barred_rider_behind_its_carrier() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let carrier = summon(&mut state, "Beast of Burden", 6, Region::Surface);
    let rider = summon(&mut state, "Foot Soldier", 6, Region::Surface);
    let carrier_slot = state.unit_index(carrier).unwrap();
    let rider_slot = state.unit_index(rider).unwrap();
    state.units[carrier_slot].power_mod = 1;
    commit(&mut state, site_wall(), &registry);
    commit(
        &mut state,
        Action::PickUpCargo {
            unit_id: carrier,
            artifacts: 0,
            units: 1 << rider_slot,
        },
        &registry,
    );
    assert_eq!(state.units[rider_slot].carried_by, Some(carrier));
    let mut walked = state.clone();
    commit(&mut walked, moves(carrier, 11, Region::Surface), &registry);

    for sq in [1, 5, 11] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), 0, sq));
    }
    state.units[carrier_slot].extra_keywords.0 |= Keywords::SUBMERGE;
    state.players[0].hand.push(card("Call of the Sea"));
    let caster_id = state.players[0].avatar_unit_id;
    commit(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(11),
            target_unit: None,
        },
        &registry,
    );
    assert_eq!(state.units[carrier_slot].region, Region::Underwater);
    for state in [walked, state] {
        assert_eq!(state.units[carrier_slot].sq, 11);
        assert_eq!(state.units[rider_slot].sq, 6);
        assert_eq!(state.units[rider_slot].carried_by, None);
    }
}
