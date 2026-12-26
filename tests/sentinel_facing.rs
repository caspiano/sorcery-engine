#![cfg(feature = "ecs-replay")]

use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::ecs::snapshot::{attempt, capture, capture_death_parity};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, create_game_in_format};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

const ORIGIN: u8 = 6;
const DIRECTIONS: [(CardinalDirection, u8); 4] = [
    (CardinalDirection::North, 11),
    (CardinalDirection::East, 7),
    (CardinalDirection::South, 1),
    (CardinalDirection::West, 5),
];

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
        *site = Some(Site::played(
            card("Valley"),
            u8::from(sq != usize::from(ORIGIN)),
            sq as u8,
        ));
    }
    state.gain_mana(0, 9);
    state.players[0].hand.push(card("Sentinel Trap"));
    state
}

fn place(sq: u8, direction: CardinalDirection) -> Action {
    Action::CastFacingArtifact {
        hand_idx: 0,
        sq,
        direction,
    }
}

#[test]
fn sentinel_initial_facing_offers_and_damage_match_each_cardinal_direction() {
    let registry = StaticScriptRegistry::build();
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        let targets = DIRECTIONS.map(|(_, sq)| {
            summon_token_at(&mut state, "Field Laborers", 1, sq, Region::Surface).unwrap()
        });
        let expected = CardinalDirection::ALL.map(|direction| place(ORIGIN, direction));
        let facing_offers = |actions: Vec<Action>| {
            actions
                .into_iter()
                .filter(|action| {
                    matches!(
                        action,
                        Action::CastFacingArtifact { .. }
                            | Action::CastArtifact { .. }
                            | Action::CastCarriedArtifact { .. }
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            facing_offers(expand_actions_with(&state, 0, &registry)),
            expected
        );
        let owner = 0u8.try_into().unwrap();
        let opponent = 1u8.try_into().unwrap();
        assert_eq!(
            facing_offers(observe_for_policy(&state, owner, &registry).visible_choices),
            expected
        );
        assert!(
            facing_offers(observe_for_policy(&state, opponent, &registry).visible_choices)
                .is_empty()
        );

        DIRECTIONS.map(|(direction, _)| {
            let mut branch = state.clone();
            let action = place(ORIGIN, direction);
            let previous_mana = branch.available_mana(0);
            assert_eq!(
                attempt(&mut branch, 0, 0, action, &registry)["result"]["variant"],
                "Advanced"
            );
            assert_eq!(branch.available_mana(0), previous_mana - 4);
            let first_view = observe_for_policy(&branch, owner, &registry);
            let second_view = observe_for_policy(&branch, opponent, &registry);
            let facing = DIRECTIONS
                .iter()
                .position(|(facing, _)| *facing == direction)
                .unwrap();
            assert_eq!(usize::from(first_view.artifacts[0].facing), facing);
            assert_eq!(
                second_view.artifacts[0].facing,
                first_view.artifacts[0].facing
            );

            let before_refusal = capture(&branch);
            assert_eq!(
                attempt(&mut branch, 1, 0, action, &registry)["result"]["variant"],
                "Refused"
            );
            assert_eq!(capture(&branch), before_refusal);
            assert_eq!(
                attempt(&mut branch, 2, 0, Action::EndTurn, &registry)["result"]["variant"],
                "Advanced"
            );
            for (index, id) in targets.into_iter().enumerate() {
                assert_eq!(branch.unit_index(id).is_none(), index == facing);
            }
            assert_eq!(
                usize::from(branch.artifacts[0].facing),
                (facing + 1) % DIRECTIONS.len()
            );
            capture_death_parity(&branch)
        })
    });
    assert_eq!(first, replay);

}

#[test]
fn sentinel_refuses_invalid_declarations_and_preserves_archived_north() {
    let registry = StaticScriptRegistry::build();
    let state = realm();
    let north = place(ORIGIN, CardinalDirection::North);
    for (number, (mut branch, player, action)) in [
        (state.clone(), 1, north),
        (state.clone(), 0, place(5, CardinalDirection::East)),
        (state.clone(), 0, place(u8::MAX, CardinalDirection::North)),
    ]
    .into_iter()
    .enumerate()
    {
        let before = capture(&branch);
        assert_eq!(
            attempt(&mut branch, number, player, action, &registry)["result"]["variant"],
            "Refused"
        );
        assert_eq!(capture(&branch), before);
    }
    for (substitute, phase) in [
        ("Sword and Shield", Phase::Main),
        ("Sentinel Trap", Phase::Start),
    ] {
        let mut branch = state.clone();
        branch.players[0].hand[0] = card(substitute);
        branch.phase = phase;
        let before = capture(&branch);
        assert_eq!(
            attempt(&mut branch, 4, 0, north, &registry)["result"]["variant"],
            "Refused"
        );
        assert_eq!(capture(&branch), before);
    }

    let mut historical = state.clone();
    let old = Action::CastArtifact {
        hand_idx: 0,
        sq: ORIGIN,
        region: Region::Surface,
    };
    let historical_cast = attempt(&mut historical, 0, 0, old, &registry);
    assert_eq!(historical_cast["input"]["variant"], "CastArtifact");
    assert_eq!(historical_cast["result"]["variant"], "Advanced");
    let mut explicit = state;
    assert_eq!(
        attempt(&mut explicit, 0, 0, north, &registry)["result"]["variant"],
        "Advanced"
    );
    assert_eq!(capture(&historical), capture(&explicit));
}

#[test]
fn sentinel_casts_from_a_hand_index_beyond_legacy_width() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let other = card("Sword and Shield");
    for _ in 0..256 {
        state.players[0].hand.insert(0, other);
    }
    let expected = CardinalDirection::ALL.map(|direction| Action::CastFacingArtifact {
        hand_idx: 256,
        sq: ORIGIN,
        direction,
    });
    let offered = expand_actions_with(&state, 0, &registry);
    assert_eq!(
        offered
            .iter()
            .copied()
            .filter(|action| matches!(action, Action::CastFacingArtifact { .. }))
            .collect::<Vec<_>>(),
        expected,
    );
    let viewer = 0u8.try_into().unwrap();
    let observation = observe_for_policy(&state, viewer, &registry);
    assert!(observation.visible_choices.contains(&expected[0]));
    assert_eq!(observation.hand[256], card("Sentinel Trap"));
    assert_eq!(
        attempt(&mut state, 0, 0, expected[0], &registry)["result"]["variant"],
        "Advanced"
    );
    assert_eq!(state.players[0].hand.as_slice(), &[other; 256]);
    assert_eq!(state.artifacts[0].card, card("Sentinel Trap"));
}

#[test]
fn sentinel_fires_across_a_connected_edge_and_rotates_at_a_planar_edge() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[4] = Some(Site::played(card("Valley"), 0, 4));
    assert_eq!(
        attempt(
            &mut state,
            0,
            0,
            place(4, CardinalDirection::East),
            &registry
        )["result"]["variant"],
        "Advanced"
    );
    let west = summon_token_at(&mut state, "Field Laborers", 1, 0, Region::Surface).unwrap();
    state.players[0].hand.push(card("Magellan Globe"));
    let mut connected = state.clone();
    assert_eq!(
        attempt(
            &mut connected,
            1,
            0,
            Action::CastArtifact {
                hand_idx: 0,
                sq: ORIGIN,
                region: Region::Surface,
            },
            &registry
        )["result"]["variant"],
        "Advanced"
    );
    for (mut branch, wrap) in [(state, false), (connected, true)] {
        assert_eq!(branch.edges_connected(), wrap);
        assert_eq!(
            attempt(&mut branch, 2, 0, Action::EndTurn, &registry)["result"]["variant"],
            "Advanced"
        );
        assert_eq!(branch.unit_index(west).is_none(), wrap);
        assert_eq!(branch.artifacts[0].facing, 2);
    }
}

#[test]
fn sentinel_hits_an_oversized_unit_by_its_occupied_location() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let giant = summon_token_at(&mut state, "Mountain Giant", 1, 0, Region::Surface).unwrap();
    let giant_slot = state.unit_index(giant).unwrap();
    state.units[giant_slot].damage = 4;
    let surface = summon_token_at(&mut state, "Field Laborers", 0, 1, Region::Surface).unwrap();
    let subsurface =
        summon_token_at(&mut state, "Entombed", 1, 1, Region::Underground).unwrap();
    assert_eq!(
        attempt(
            &mut state,
            0,
            0,
            place(ORIGIN, CardinalDirection::South),
            &registry
        )["result"]["variant"],
        "Advanced"
    );
    assert_eq!(
        attempt(&mut state, 1, 0, Action::EndTurn, &registry)["result"]["variant"],
        "Advanced"
    );
    assert!(state.unit_index(giant).is_none());
    assert!(state.unit_index(surface).is_none());
    assert!(state.unit_index(subsurface).is_some());
    assert_eq!(state.artifacts[0].facing, 3);
}
