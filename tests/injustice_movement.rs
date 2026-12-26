use sorcery_engine::engine::Activation;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection::North, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

const START: u8 = 6;
const ARRIVAL: u8 = 11;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Persecutor"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.sites[3] = Some(Site::played(card("Spire"), 0, 3));
    state.sites[4] = Some(Site::played(card("Active Volcano"), 0, 4));
    state.gain_mana(0, 14);
    state
}

#[track_caller]
fn apply(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "action missing from the legal choices: {action:?}"
    );
    let mut trace = vec![];
    apply_action_with::<true, _>(state, 0, action, registry, &mut trace).unwrap();
    trace
}

fn cast_wall(state: &mut GameState, registry: &StaticScriptRegistry, name: &str) {
    state.players[0].hand.insert(0, card(name));
    apply(
        state,
        registry,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: START,
                direction: North,
            },
        },
    );
}

fn push(state: &mut GameState, registry: &StaticScriptRegistry) {
    state.players[0].hand.insert(0, card("Windblast"));
    apply(
        state,
        registry,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: state.players[0].avatar_unit_id,
            target: CastTarget::Movement(MovementTarget::Direction(North)),
        },
    );
}

#[test]
fn wall_damage_lets_a_two_power_smite_finish_a_five_power_enemy() {
    let registry = StaticScriptRegistry::build();
    for (wall, crossing_damage) in [
        (None, 0),
        (Some("Wall of Brambles"), 2),
        (Some("Wall of Fire"), 3),
    ] {
        let mut state = realm();
        let enemy =
            summon_token_at(&mut state, "Slumbering Giantess", 1, START, Region::Surface)
                .unwrap();
        let ally = summon_token_at(&mut state, "Flagellant", 0, 5, Region::Surface).unwrap();
        if let Some(wall) = wall {
            cast_wall(&mut state, &registry, wall);
        }
        push(&mut state, &registry);
        let victim = &state.units[state.unit_index(enemy).unwrap()];
        assert_eq!((victim.sq, victim.damage), (ARRIVAL, crossing_damage));
        state.players[0].hand.insert(0, card("Smite"));
        apply(
            &mut state,
            &registry,
            Action::CastMagic {
                hand_idx: 0,
                caster_id: ally,
                target_sq: None,
                target_unit: Some(enemy),
            },
        );
        let damage = state.unit_index(enemy).map(|i| state.units[i].damage);
        let expected = (crossing_damage < 3).then_some(crossing_damage + 2);
        assert_eq!(damage, expected, "Frames, {wall:?}");
    }
}

#[test]
fn a_displaced_enemy_can_be_branded_and_smitten_from_the_new_position() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let enemy =
        summon_token_at(&mut state, "Field Laborers", 1, START, Region::Surface).unwrap();
    let ally = summon_token_at(&mut state, "Noxious Corpse", 0, 5, Region::Surface).unwrap();
    let judge = state.players[0].avatar_unit_id;
    push(&mut state, &registry);
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].sq, ARRIVAL);
    apply(
        &mut state,
        &registry,
        Action::ActivateAbility {
            source_id: judge,
            ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(enemy) },
        },
    );
    state.players[0].hand.insert(0, card("Smite"));
    apply(
        &mut state,
        &registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: ally,
            target_sq: None,
            target_unit: Some(enemy),
        },
    );
    assert!(state.unit_index(enemy).is_none(), "Frames");
    assert!(state.players[1].banished.contains(&card("Field Laborers")));
}

#[test]
fn a_push_can_damage_a_minion_at_both_the_border_and_the_destination() {
    let registry = StaticScriptRegistry::build();
    for (wall, wall_damage) in [("Wall of Fire", 3), ("Wall of Brambles", 2)] {
        let mut state = realm();
        state.sites[ARRIVAL as usize] = Some(Site::played(card("Briar Patch"), 0, ARRIVAL));
        let target =
            summon_token_at(&mut state, "Slumbering Giantess", 1, START, Region::Surface)
                .unwrap();
        cast_wall(&mut state, &registry, wall);
        push(&mut state, &registry);
        let target = &state.units[state.unit_index(target).unwrap()];
        assert_eq!((target.sq, target.damage), (ARRIVAL, wall_damage + 1));
    }
}
