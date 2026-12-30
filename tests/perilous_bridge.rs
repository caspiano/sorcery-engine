use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, CardinalDirection, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::movement::MovePath;
use sorcery_engine::state::{GameFormat, GameState, Phase, PlayerId, Site};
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
    state.sites[6] = Some(Site::played(card("Perilous Bridge"), 0, 6));
    for unit in &mut state.units {
        unit.tapped = true;
    }
    state
}

fn summon(state: &mut GameState, name: &str, player: PlayerId, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

fn location(state: &GameState, unit_id: u16) -> Loc {
    let unit = &state.units[state.unit_index(unit_id).unwrap()];
    Loc {
        sq: unit.sq,
        region: unit.region,
    }
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

#[track_caller]
fn assert_invalid(
    state: &GameState,
    player: PlayerId,
    action: Action,
    registry: &StaticScriptRegistry,
) {
    let offers = expand_actions_with(state, player, registry);
    assert!(!offers.contains(&action), "unexpected offer for {action:?}");
    let mut attempted = state.clone();
    assert!(
        apply_action_with::<false, _>(&mut attempted, player, action, registry, &mut vec![])
            .is_err()
    );
    assert_eq!(expand_actions_with(&attempted, player, registry), offers);
}

#[track_caller]
fn commit(
    state: &mut GameState,
    player: PlayerId,
    action: Action,
    registry: &StaticScriptRegistry,
) {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "missing offer for {action:?}"
    );
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
}

#[test]
fn bridge_blocks_its_top_edge_both_ways_and_follows_control() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let bridge = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let north = summon(&mut state, "Field Laborers", 0, 11, Region::Surface);
    let from = |unit_id, sq| Action::MoveUnit {
        unit_id,
        dest: surface(sq),
    };
    assert_invalid(&state, 0, from(bridge, 11), &registry);
    assert_invalid(&state, 0, from(north, 6), &registry);
    commit(&mut state.clone(), 0, from(bridge, 7), &registry);
    commit(&mut state.clone(), 0, from(bridge, 1), &registry);

    let mut silenced = state.clone();
    silenced.sites[6].as_mut().unwrap().silenced = true;
    commit(&mut silenced, 0, from(bridge, 11), &registry);
    assert_eq!(location(&silenced, bridge), surface(11));

    state.sites[6].as_mut().unwrap().controller = 1;
    assert_invalid(&state, 0, from(bridge, 1), &registry);
    commit(&mut state, 0, from(bridge, 11), &registry);
    assert_eq!(location(&state, bridge), surface(11));
}

#[test]
fn bridge_blocks_intermediate_path_steps_and_defender_arrivals() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    // A reachable movement hook makes the action generator enumerate explicit paths.
    state.sites[5] = Some(Site::played(card("Bottomless Pit"), 0, 5));
    let unit_id = summon(&mut state, "Fine Courser", 0, 1, Region::Surface);
    let via_bridge = |sq| Action::MoveByPath {
        unit_id,
        path: MovePath::from_steps(&[surface(6), surface(sq)]).unwrap(),
        attack: None,
    };
    assert_invalid(&state, 0, Action::MoveUnit { unit_id, dest: surface(11) }, &registry);
    assert!(!expand_actions_with(&state, 0, &registry).contains(&via_bridge(11)));
    let first = MovePath::from_steps(&[surface(6)]).unwrap();
    assert!(state.route_extensions(unit_id, first).iter().all(|path| path.destination() != Some(surface(11))));
    let host = sorcery_engine::session::Session::from_study_state(state.clone());
    let decision = host.decision(0.try_into().unwrap()).unwrap();
    assert!(decision.route_choice(unit_id, MovePath::from_steps(&[surface(6), surface(11)]).unwrap()).is_none());
    // Codex, Path. Check the crossing at the second step of an explicit
    // declaration. The unit has already entered the bridge and tapped.
    let mut stopped = state.clone();
    apply_action_with::<false, _>(&mut stopped, 0, via_bridge(11), &registry, &mut vec![]).unwrap();
    assert_eq!(location(&stopped, unit_id), surface(6));
    assert!(stopped.units[stopped.unit_index(unit_id).unwrap()].tapped);
    commit(&mut state, 0, via_bridge(7), &registry);
    assert_eq!(location(&state, unit_id), surface(7));

    let mut combat = realm();
    combat.sites[11].as_mut().unwrap().controller = 1;
    let attacker = summon(&mut combat, "Field Laborers", 0, 11, Region::Surface);
    let defender = summon(&mut combat, "Field Laborers", 1, 6, Region::Surface);
    let attack = Action::AttackSite {
        attacker_id: attacker,
        sq: 11,
    };
    let mut silenced = combat.clone();
    silenced.sites[6].as_mut().unwrap().silenced = true;
    commit(&mut combat, 0, attack, &registry);
    assert!(!combat.has_pending_response());
    commit(&mut silenced, 0, attack, &registry);
    let units = 1 << silenced.unit_index(defender).unwrap();
    commit(&mut silenced, 1, Action::Defend { units }, &registry);
    assert!(silenced.unit_index(defender).is_none());
}

#[test]
fn bridge_allows_airborne_subsurface_and_teleport_but_stops_a_ground_push() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let flier = summon(&mut state, "Cloud Spirit", 0, 6, Region::Surface);
    let burrower = summon(&mut state, "Cave Trolls", 0, 6, Region::Underground);
    let ground = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);

    let underground = Loc {
        sq: 11,
        region: Region::Underground,
    };
    commit(
        &mut state.clone(),
        0,
        Action::MoveUnit {
            unit_id: flier,
            dest: surface(11),
        },
        &registry,
    );
    commit(
        &mut state.clone(),
        0,
        Action::MoveUnit {
            unit_id: burrower,
            dest: underground,
        },
        &registry,
    );

    state.players[0].hand.push(card("Windblast"));
    state.gain_mana(0, 5);
    let caster_id = state.players[0].avatar_unit_id;
    commit(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Direction(CardinalDirection::North)),
        },
        &registry,
    );
    assert_eq!(location(&state, ground), surface(6));
    assert_eq!(location(&state, flier), surface(11));

    state.players[0].hand.push(card("Blink"));
    commit(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &registry,
    );
    commit(
        &mut state,
        0,
        Action::Teleport {
            unit_id: ground,
            dest: surface(11),
        },
        &registry,
    );
    assert_eq!(location(&state, ground), surface(11));
}

#[test]
fn bridge_can_stop_dodge_roll_while_wisp_evasion_teleports() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let attacker = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let target = summon(&mut state, "Field Laborers", 1, 6, Region::Surface);
    let wisp = summon(&mut state, "Wills-o'-the-Wisp", 1, 6, Region::Surface);
    for sq in [10, 12] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), 1, sq));
    }
    let attack = |target_id| Action::AttackUnit {
        attacker_id: attacker,
        target_id,
    };

    let mut dodge = state.clone();
    dodge.players[1].hand.push(card("Dodge Roll"));
    let caster_id = dodge.players[1].avatar_unit_id;
    commit(&mut dodge, 0, attack(target), &registry);
    commit(
        &mut dodge,
        1,
        Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly },
        &registry,
    );
    let roll = |sq| Action::Evade {
        dest: Some(surface(sq)),
    };
    assert_invalid(&dodge, 1, roll(11), &registry);
    commit(&mut dodge, 1, roll(7), &registry);
    assert_eq!(location(&dodge, target), surface(7));

    commit(&mut state, 0, attack(wisp), &registry);
    commit(
        &mut state,
        1,
        Action::Evade {
            dest: Some(surface(11)),
        },
        &registry,
    );
    assert_eq!(location(&state, wisp), surface(11));
}

#[test]
fn bridge_blocks_a_connected_perimeter_edge() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[16] = Some(Site::played(card("Perilous Bridge"), 0, 16));
    state.magellan_wrap = true;
    let unit_id = summon(&mut state, "Field Laborers", 0, 16, Region::Surface);
    let crossing = Action::MoveUnit {
        unit_id,
        dest: surface(1),
    };
    assert_invalid(&state, 0, crossing, &registry);
    state.sites[16].as_mut().unwrap().silenced = true;
    commit(&mut state, 0, crossing, &registry);
    assert_eq!(location(&state, unit_id), surface(1));
}
