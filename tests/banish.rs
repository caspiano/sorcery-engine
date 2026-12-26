use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, PlayerId, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn carry(state: &mut GameState, carrier: u16, name: &str, owner: PlayerId) -> u16 {
    let unit = state.units[state.unit_index(carrier).unwrap()];
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: unit.controller,
        sq: unit.sq,
        region: unit.region,
        carried_by: Some(carrier),
        tapped: false,
        facing: 0,
    });
    id
}

fn disintegrate() -> (GameState, Vec<TraceHit>) {
    let deck = || DeckSpec {
        avatar: card("Avatar of Fire"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        1,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, name, owner) in [
        (1, "Valley", 0),
        (2, "Active Volcano", 0),
        (3, "Active Volcano", 0),
        (7, "Spire", 1),
        (8, "Spire", 1),
    ] {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    let stolen = card("Bone Spear");
    state.players[0].hand.push(stolen);
    state.players[1].hand.push(card("Pith Imp"));
    let registry = StaticScriptRegistry::build();
    let mut trace = Vec::new();
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 7,
        region: Region::Surface,
    };
    assert!(expand_actions_with(&state, 1, &registry).contains(&cast));
    apply_action_with::<true, _>(&mut state, 1, cast, &registry, &mut trace).unwrap();
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card == card("Pith Imp"))
        .unwrap()
        .id;
    assert_eq!(state.pith_imp_spells(imp, 1).collect::<Vec<_>>(), [stolen]);

    let beast = summon_token_at(&mut state, "Beast of Burden", 1, 7, Region::Surface).unwrap();
    let rider = summon_token_at(&mut state, "Field Laborers", 1, 7, Region::Surface).unwrap();
    let survivor = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    for id in [imp, rider] {
        let index = state.unit_index(id).unwrap();
        state.units[index].carried_by = Some(beast);
    }
    carry(&mut state, beast, "Bull Whip", 0);
    let dropped = carry(&mut state, imp, "Torshammar Trinket", 1);
    carry(&mut state, beast, "Amethyst Core", 0);
    carry(&mut state, beast, "Treasure", 1);

    state.active_player = 0;
    state.players[0].hand.push(card("Disintegrate"));
    let spell = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: Some(beast),
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&spell));
    apply_action_with::<true, _>(&mut state, 0, spell, &registry, &mut trace).unwrap();
    assert!(
        [beast, imp, rider]
            .into_iter()
            .all(|id| state.unit_index(id).is_none())
    );
    assert_eq!(state.unit_index(survivor), Some(2));
    assert_eq!(state.players[0].hand.as_slice(), &[stolen]);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Disintegrate")]
    );
    assert_eq!(
        state.players[0].banished.as_slice(),
        &[card("Amethyst Core"), card("Bull Whip")]
    );
    assert_eq!(
        state.players[1].banished.as_slice(),
        &[
            card("Beast of Burden"),
            card("Pith Imp"),
            card("Field Laborers")
        ]
    );
    let [artifact] = state.artifacts.as_slice() else {
        panic!("expected the rider's dropped artifact")
    };
    assert_eq!(
        (
            artifact.id,
            artifact.carried_by,
            artifact.sq,
            artifact.region
        ),
        (dropped, None, 7, Region::Surface)
    );
    (state, trace)
}

#[test]
fn disintegrate_preserves_banish_order_and_returns_a_riders_stolen_spell() {
    let (first, first_trace) = disintegrate();
    let (replay, replay_trace) = disintegrate();
    #[cfg(feature = "ecs-replay")]
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture(&first),
        sorcery_engine::ecs::snapshot::capture(&replay)
    );
    #[cfg(not(feature = "ecs-replay"))]
    assert_eq!(first.players[0].hand, replay.players[0].hand);
    assert_eq!(format!("{first_trace:?}"), format!("{replay_trace:?}"));
}
