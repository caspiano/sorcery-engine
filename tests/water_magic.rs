use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, CardinalDirection, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm(spell: &str) -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Water").unwrap(),
        spellbook: Vec::new(),
        atlas: Vec::new(),
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        17,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0].hand.push(card_by_name(spell).unwrap());
    let pond = card_by_name("Pond").unwrap();
    let valley = card_by_name("Valley").unwrap();
    for (square, slot) in state.sites.iter_mut().enumerate() {
        let card = if square < 4 { pond } else { valley };
        *slot = Some(Site::played(card, 0, square as u8));
    }
    state
}

fn apply(state: &mut GameState, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(
        state,
        0,
        action,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
}

#[test]
fn stormy_seas_submerges_artifacts_and_minions_at_one_water_site() {
    let mut state = realm("Stormy Seas");
    state.sites[0].as_mut().unwrap().controller = 1;
    let caster_id = state.players[0].avatar_unit_id;
    let swimmer =
        summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 0, Region::Surface).unwrap();
    let other =
        summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 1, Region::Surface).unwrap();
    let artifact = card_by_name("Bull Whip").unwrap();
    for square in [0, 1] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: artifact,
            owner: 1,
            controller: 1,
            sq: square,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
    }
    let cast = |square| Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(square),
        target_unit: None,
    };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&cast(4)));
    assert!(apply(&mut state, cast(4)).is_err());
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast(0)));
    apply(&mut state, cast(0)).unwrap();

    assert_eq!(
        state.units[state.unit_index(swimmer).unwrap()].region,
        Region::Underwater
    );
    assert_eq!(
        state.units[state.unit_index(other).unwrap()].region,
        Region::Surface
    );
    assert_eq!(state.artifacts[0].region, Region::Underwater);
    assert_eq!(state.artifacts[1].region, Region::Surface);
}

#[test]
fn wave_of_eviction_requires_a_controlled_water_origin() {
    let mut state = realm("Wave of Eviction");
    state.sites[1].as_mut().unwrap().controller = 1;
    state.sites[3] = None;
    let caster_id = state.players[0].avatar_unit_id;
    let cast = |origin| Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id,
        target: CastTarget::Movement(MovementTarget::Line { origin, direction: CardinalDirection::East }),
    };
    let legal = expand_actions_without_hooks(&state, 0);
    for origin in [1, 3, 4] {
        assert!(!legal.contains(&cast(origin)));
        assert!(apply(&mut state, cast(origin)).is_err());
    }
    assert!(legal.contains(&cast(0)));
    apply(&mut state, cast(0)).unwrap();
}

#[test]
fn the_flood_applies_to_sites_played_into_voids_after_cast() {
    let mut state = realm("The Flood");
    state.sites[7] = None;
    let valley = card_by_name("Valley").unwrap();
    state.players[0].hand.push(valley);
    let caster_id = state.players[0].avatar_unit_id;
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
    apply(&mut state, cast).unwrap();

    assert_ne!(state.terrain_masks().water & (1 << 6), 0);
    assert_ne!(state.terrain_masks().void & (1 << 7), 0);
    apply(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 }).unwrap();
    assert_eq!(state.sites[7].unwrap().card, valley);
    assert_ne!(state.terrain_masks().water & (1 << 7), 0);
    apply(&mut state, Action::EndTurn).unwrap();
    assert_ne!(state.terrain_masks().water & (1 << 6), 0);
    assert_ne!(state.terrain_masks().water & (1 << 7), 0);
}
