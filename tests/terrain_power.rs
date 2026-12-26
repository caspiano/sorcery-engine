use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    query::{View, validate_world},
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let decks = std::array::from_fn(|player| DeckSpec {
        avatar: card(if player == 0 { avatar } else { "Sorcerer" }),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (player, sq) in [6, 18].into_iter().enumerate() {
        let avatar = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[avatar].sq = sq;
    }
    state
}

fn site(state: &mut GameState, sq: u8, name: &str, player: u8) {
    state.sites[usize::from(sq)] = Some(Site::played(card(name), player, sq));
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn stats(state: &GameState, id: u16) -> (i16, i16) {
    let unit = unit(state, id);
    (state.unit_attack(unit), state.unit_defence(unit))
}

#[track_caller]
fn act(state: &mut GameState, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(state, 0, action, registry, &mut vec![]).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
}

fn cast(state: &mut GameState, name: &str, sq: u8, registry: &StaticScriptRegistry) -> u16 {
    state.players[0].hand.push(card(name));
    act(
        state,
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
        .expect("cast minion survived")
        .id
}

fn play_site(state: &mut GameState, name: &str, sq: u8, registry: &StaticScriptRegistry) {
    state.players[0].hand.push(card(name));
    act(state, Action::AvatarPlaySite { hand_idx: 0, sq }, registry);
}

#[test]
fn anui_undine_gains_power_when_a_site_joins_two_bodies_of_water() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    for sq in [5, 6, 8, 14] {
        site(&mut state, sq, "Pond", 0);
    }
    site(&mut state, 11, "Pond", 1);
    for sq in [0, 1, 4, 10] {
        site(&mut state, sq, "Valley", 0);
    }
    let undine = cast(&mut state, "Anui Undine", 6, &registry);
    assert_eq!(stats(&state, undine), (3, 3));
    assert!(
        state
            .unit_keywords(unit(&state, undine))
            .has(Keywords::SUBMERGE)
    );

    play_site(&mut state, "Pond", 7, &registry);
    assert_eq!(stats(&state, undine), (5, 5));

    // The Pond at 14 is adjacent only diagonally to this body of water.
    assert!(state.sites[14].is_some());
}

#[test]
fn myrmidons_count_their_connected_span_even_across_site_owners() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    for sq in 0..20 {
        if sq != 7 {
            site(&mut state, sq, "Pond", 0);
        }
    }
    for sq in [5, 6, 8, 17, 18, 19] {
        site(&mut state, sq, "Valley", 0);
    }
    site(&mut state, 11, "Valley", 1);
    let myrmidons = cast(&mut state, "Myrmidons", 6, &registry);
    assert_eq!(stats(&state, myrmidons), (3, 3));
    assert!(
        state
            .unit_keywords(unit(&state, myrmidons))
            .has(Keywords::BURROWING)
    );

    play_site(&mut state, "Wasteland", 7, &registry);
    assert_eq!(stats(&state, myrmidons), (5, 5));
}

#[test]
fn talamh_counts_adjacent_sites_and_avatar_of_earth_counts_nearby_earth_affinity() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    for sq in [0, 6, 12, 13, 14, 19] {
        site(&mut state, sq, "Valley", 0);
    }
    site(&mut state, 1, "Pond", 0);
    site(&mut state, 2, "Aqueduct", 1);
    site(&mut state, 5, "Rubble", 0);
    state.sites[5].as_mut().unwrap().is_rubble = true;
    site(&mut state, 11, "Wasteland", 0);
    let earth = state.players[0].avatar_unit_id;
    assert_eq!(stats(&state, earth), (5, 5));

    let talamh = cast(&mut state, "Talamh Dreig", 6, &registry);
    assert_eq!(stats(&state, talamh), (10, 10));
    play_site(&mut state, "Valley", 7, &registry);
    assert_eq!(stats(&state, talamh), (11, 11));
    assert_eq!(stats(&state, earth), (6, 6));
}

#[test]
fn ghost_crabs_count_empty_squares_and_the_void_site_in_their_row() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    site(&mut state, 5, "Pond", 0);
    site(&mut state, 6, "Pond", 0);
    site(&mut state, 8, "The Void", 1);

    let crabs = cast(&mut state, "Aaj-kegon Ghost Crabs", 6, &registry);
    let keywords = state.unit_keywords(unit(&state, crabs));
    assert!(keywords.has(Keywords::SUBMERGE));
    assert!(keywords.has(Keywords::VOIDWALK));
    assert_eq!(stats(&state, crabs), (3, 3));

    play_site(&mut state, "Pond", 7, &registry);
    assert_eq!(stats(&state, crabs), (2, 2));

    state.sites[8].as_mut().unwrap().silenced = true;
    assert_eq!(stats(&state, crabs), (1, 1));
}
