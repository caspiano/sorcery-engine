use sorcery_engine::engine::Placement;
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{
    observation::observe_for_policy,
    query::{View, validate_world},
};
use sorcery_engine::effects::NoopRegistry;
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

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
        create_game_in_format(decks, 5, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Aqueduct"), 0, sq as u8));
    }
    let index = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[index].sq = 12;
    state.units[index].region = Region::Surface;
    state.sites[13] = Some(Site::played(card("Aqueduct"), 1, 13));
    state.sites[14] = None;
    state.sites[11] = Some(Site::played(card("Valley"), 0, 11));
    state
}

fn cast_magic(state: &mut GameState, name: &str, target_sq: Option<u8>) {
    let hand_idx = state.players[0].hand.len().try_into().unwrap();
    state.players[0].hand.push(card(name));
    let caster_id = state.players[0].avatar_unit_id;
    let action = Action::CastMagic {
        hand_idx,
        caster_id,
        target_sq,
        target_unit: None,
    };
    assert!(expand_actions_without_hooks(state, 0).contains(&action));
    apply_action_without_hooks(state, 0, action).unwrap();
}

fn equip(state: &mut GameState, name: &str) -> u16 {
    let unit_id = state.players[0].avatar_unit_id;
    let hand_idx = state.players[0].hand.len().try_into().unwrap();
    state.players[0].hand.push(card(name));
    let action = Action::CastCarriedArtifact { hand_idx, unit_id };
    assert!(expand_actions_without_hooks(state, 0).contains(&action));
    apply_action_without_hooks(state, 0, action).unwrap();
    state.artifacts.last().unwrap().id
}

fn choice(artifact_id: u16, sq: u8, region: Region) -> Action {
    Action::ChoosePlacement {
        placement: Some(Placement::ArtifactCopy {
            artifact_id,
            dest: Loc { sq, region },
            facing: None,
        }),
    }
}

#[test]
fn replication_chooses_a_carried_source_and_conjures_on_an_enemy_site() {
    let mut state = realm();
    let whip = equip(&mut state, "Bull Whip");
    state.players[0].hand.push(card("Torshammar Trinket"));
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 12,
            region: Region::Surface,
        },
    )
    .unwrap();
    let loose = state.artifacts.last().unwrap().id;

    cast_magic(&mut state, "Replication", None);
    assert!(!state.players[0].cemetery.contains(&card("Replication")));
    let offers = expand_actions_without_hooks(&state, 0);
    let chosen = choice(whip, 13, Region::Surface);
    assert!(offers.contains(&chosen));
    assert!(offers.contains(&choice(whip, 13, Region::Underwater)));
    assert!(offers.contains(&choice(whip, 11, Region::Underground)));
    assert!(offers.contains(&choice(whip, 14, Region::Void)));
    assert!(!offers.contains(&choice(loose, 12, Region::Surface)));
    assert!(!offers.contains(&choice(whip, 14, Region::Surface)));
    assert!(expand_actions_without_hooks(&state, 1).is_empty());
    assert!(apply_action_without_hooks(&mut state, 1, chosen).is_err());
    assert!(apply_action_without_hooks(&mut state, 0, choice(loose, 12, Region::Surface)).is_err());
    assert!(apply_action_without_hooks(&mut state, 0, choice(whip, 14, Region::Surface)).is_err());
    assert_eq!(expand_actions_without_hooks(&state, 0), offers);

    let mut cloned = state.clone();
    for current in [&mut state, &mut cloned] {
        apply_action_without_hooks(current, 0, chosen).unwrap();
        let copies =
            observe_for_policy(current, 1u8.try_into().unwrap(), &NoopRegistry).artifacts;
        let original = copies.iter().find(|row| row.id == whip).unwrap();
        let copy = copies.iter().find(|row| row.copied_token).unwrap();
        assert_eq!(copy.card, original.card);
        assert_ne!(copy.id, original.id);
        assert_eq!(
            copy.location,
            Loc {
                sq: 13,
                region: Region::Surface
            }
        );
        assert!(original.carried_by.is_some());
        assert!(copy.carried_by.is_none());
        assert!(apply_action_without_hooks(current, 0, chosen).is_err());
        cast_magic(current, "Dispel", Some(13));
        assert!(current.artifacts.iter().any(|row| row.id == whip));
        assert!(current.artifacts.iter().all(|row| row.id != copy.id));
        assert_eq!(
            current.players[0].cemetery.as_slice(),
            &[card("Replication"), card("Dispel")]
        );
        assert!(current.players[0].banished.is_empty());
        validate_world(View::new(current)).unwrap();
    }
}

#[test]
fn copied_trinket_uses_printed_power_but_cannot_create_a_card_in_hand() {
    let mut state = realm();
    let original = equip(&mut state, "Torshammar Trinket");
    let unit_id = state.players[0].avatar_unit_id;
    let prior = state.unit_defence(state.avatar_of(0).unwrap());
    cast_magic(&mut state, "Replication", None);
    apply_action_without_hooks(&mut state, 0, choice(original, 12, Region::Surface)).unwrap();
    let artifact_id = state.artifacts.last().unwrap().id;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::PickUp {
            unit_id,
            artifact_id,
        },
    )
    .unwrap();
    assert_eq!(state.unit_defence(state.avatar_of(0).unwrap()), prior + 1);

    apply_action_without_hooks(&mut state, 0, Action::EndTurn).unwrap();
    assert!(state.artifacts.is_empty());
    assert_eq!(state.players[0].hand, [card("Torshammar Trinket")]);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Replication")]);
    assert!(state.players[0].banished.is_empty());
    validate_world(View::new(&state)).unwrap();
}

#[test]
fn replication_resolves_without_a_choice_when_the_caster_carries_nothing() {
    let mut state = realm();
    cast_magic(&mut state, "Replication", None);
    assert!(!state.has_pending_response());
    assert!(state.artifacts.is_empty());
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Replication")]);
}
