use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.players[0].hand.push(card("Doomsday Device"));
    for player in &mut state.players {
        player.spellbook.extend([card("Zap!"); 4]);
    }
    set_avatar_square(&mut state, 0, 4);
    set_avatar_square(&mut state, 1, 19);
    state
}

fn set_avatar_square(state: &mut GameState, player: u8, square: u8) {
    let index = state
        .unit_index(state.players[usize::from(player)].avatar_unit_id)
        .unwrap();
    state.units[index].sq = square;
}

fn counters(state: &GameState, player: u8, registry: &StaticScriptRegistry) -> Option<u8> {
    observe(state, player.try_into().unwrap(), registry)
        .artifacts
        .iter()
        .find(|row| row.card == card("Doomsday Device"))
        .and_then(|row| row.counters)
}

#[track_caller]
fn act(state: &mut GameState, action: Action, registry: &StaticScriptRegistry) {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "missing {action:?}"
    );
    apply_action_with::<false, _>(state, player, action, registry, &mut Vec::new()).unwrap();
}

fn cast_at(state: &mut GameState, sq: u8, registry: &StaticScriptRegistry) {
    act(
        state,
        Action::CastArtifact {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
        registry,
    );
}

fn count_down_to_one(state: &mut GameState, registry: &StaticScriptRegistry) {
    assert_eq!(counters(state, 0, registry), Some(6));
    for remaining in (1..=5).rev() {
        act(state, Action::EndTurn, registry);
        for viewer in [0, 1] {
            assert_eq!(counters(state, viewer, registry), Some(remaining));
        }
        act(
            state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
            registry,
        );
    }
}

#[test]
fn doomsday_holds_end_turn_for_prevention_before_applying_the_whole_grid() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    cast_at(&mut state, 0, &registry);
    count_down_to_one(&mut state, &registry);
    let turtle = summon_token_at(&mut state, "Tufted Turtles", 1, 1, Region::Surface).unwrap();
    let slot = state.unit_index(turtle).unwrap();
    state.units[slot].ward = true;
    let far = summon_token_at(&mut state, "Field Laborers", 0, 6, Region::Surface).unwrap();
    let turn = state.turn;
    act(&mut state, Action::EndTurn, &registry);
    assert_eq!(state.turn, turn);
    assert_eq!(state.action_player(), 1);
    assert_eq!(counters(&state, 0, &registry), None);
    assert_eq!(state.units[state.unit_index(far).unwrap()].damage, 0);
    let options = [DamagePrevention::Spend(PreventionKind::Printed), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    for (choice, ward) in options.into_iter().zip([true, false]) {
        let mut branch = state.clone();
        act(&mut branch, choice, &registry);
        assert_eq!(branch.turn, turn + 1);
        assert!(branch.unit_index(far).is_none());
        let turtle = &branch.units[branch.unit_index(turtle).unwrap()];
        assert_eq!(turtle.ward, ward);
        assert_eq!(turtle.damage, 0);
        assert_eq!(
            branch.players[0]
                .cemetery
                .iter()
                .filter(|&&c| c == card("Doomsday Device"))
                .count(),
            1,
        );
    }
}

#[test]
fn doomsday_ticks_on_both_turns_and_hits_the_printed_grid_in_its_region() {
    let registry = StaticScriptRegistry::build();
    let device = card("Doomsday Device");
    let mut state = realm();
    cast_at(&mut state, 0, &registry);
    count_down_to_one(&mut state, &registry);
    assert_eq!(state.active_player, 1);
    let mut branch = state.clone();

    set_avatar_square(&mut branch, 0, 0);
    set_avatar_square(&mut branch, 1, 1);
    let ring_two = summon_token_at(&mut branch, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    let ring_three =
        summon_token_at(&mut branch, "Field Laborers", 1, 11, Region::Surface).unwrap();
    let outside =
        summon_token_at(&mut branch, "Field Laborers", 1, 12, Region::Surface).unwrap();
    let past_edge =
        summon_token_at(&mut branch, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let depth = summon_token_at(&mut branch, "Entombed", 1, 1, Region::Underground).unwrap();
    let warded = summon_token_at(&mut branch, "Field Laborers", 1, 0, Region::Surface).unwrap();
    let warded_slot = branch.unit_index(warded).unwrap();
    branch.units[warded_slot].ward = true;
    act(&mut branch, Action::EndTurn, &registry);

    assert!(branch.avatar_of(0).unwrap().deaths_door);
    assert_eq!(branch.avatar_of(1).unwrap().life, 12);
    assert!(branch.unit_index(ring_two).is_none());
    assert!(branch.unit_index(ring_three).is_none());
    assert!(branch.unit_index(outside).is_some());
    assert!(branch.unit_index(past_edge).is_some());
    assert!(branch.unit_index(depth).is_some());
    assert!(!branch.units[branch.unit_index(warded).unwrap()].ward);
    assert!(branch.artifacts.is_empty());
    assert_eq!(
        branch.players[0].cemetery.as_slice(),
        &[device, card("Bosk Troll")]
    );
    assert!(!branch.players[1].cemetery.contains(&device));
    assert_eq!(counters(&state, 0, &registry), Some(1));
}

#[test]
fn carried_doomsday_moves_its_blast_origin_and_keeps_its_counters() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    set_avatar_square(&mut state, 0, 0);
    let bearer = state.players[0].avatar_unit_id;
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
        &registry,
    );
    let id = state.artifacts[0].id;
    act(
        &mut state,
        Action::MoveUnit {
            unit_id: bearer,
            dest: Loc {
                sq: 1,
                region: Region::Surface,
            },
        },
        &registry,
    );
    assert_eq!(state.artifacts[0].id, id);
    assert_eq!(state.artifacts[0].sq, 1);
    count_down_to_one(&mut state, &registry);
    set_avatar_square(&mut state, 1, 8);
    act(&mut state, Action::EndTurn, &registry);

    assert_eq!(state.avatar_of(1).unwrap().life, 18);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Doomsday Device")]
    );
}

#[test]
fn doomsday_wraps_and_applies_both_death_blows_in_one_damage_event() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    cast_at(&mut state, 0, &registry);
    state.players[0].hand.push(card("Magellan Globe"));
    cast_at(&mut state, 1, &registry);
    assert!(state.edges_connected());
    count_down_to_one(&mut state, &registry);
    set_avatar_square(&mut state, 0, 0);
    set_avatar_square(&mut state, 1, 4);
    for id in state.players.each_ref().map(|player| player.avatar_unit_id) {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].life = 0;
        state.units[slot].deaths_door = true;
        state.units[slot].door_turn = 1;
    }
    act(&mut state, Action::EndTurn, &registry);
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, None);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Doomsday Device")]
    );
}

#[test]
fn doomsday_keeps_its_last_counter_under_silence_and_dispel_cancels_the_blast() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    cast_at(&mut state, 0, &registry);
    count_down_to_one(&mut state, &registry);
    set_avatar_square(&mut state, 0, 2);
    set_avatar_square(&mut state, 1, 7);
    for (sq, site) in [(7, "Pond"), (8, "Valley"), (9, "Valley")] {
        state.sites[sq] = Some(Site::played(card(site), 1, sq as u8));
    }
    let rain = card("Acid Rain");
    state.players[1].hand.insert(0, rain);
    act(
        &mut state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 0,
        },
        &registry,
    );
    act(&mut state, Action::EndTurn, &registry);
    assert_eq!(counters(&state, 1, &registry), Some(1));
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
        &registry,
    );

    let device = card("Doomsday Device");
    let dispel = card("Dispel");
    state.players[0].hand.insert(0, dispel);
    let caster_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(0),
            target_unit: None,
        },
        &registry,
    );
    assert_eq!(counters(&state, 0, &registry), None);
    #[cfg(feature = "ecs-replay")]
    assert!(
        sorcery_engine::ecs::snapshot::capture(&state)
            .get("artifact_counters")
            .is_none()
    );
    act(&mut state, Action::EndTurn, &registry);
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    assert!(state.players[0].cemetery.contains(&device));
    assert_eq!(state.players[1].cemetery.as_slice(), &[rain]);
}

#[test]
fn doomsday_hits_every_occupied_grid_location_once() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    cast_at(&mut state, 0, &registry);
    state.players[0].hand.push(card("Magellan Globe"));
    cast_at(&mut state, 1, &registry);
    count_down_to_one(&mut state, &registry);

    let giant = summon_token_at(&mut state, "Mountain Giant", 1, 6, Region::Surface).unwrap();
    set_avatar_square(&mut state, 1, 10);
    act(&mut state, Action::EndTurn, &registry);

    // The Giant occupies squares 6, 7, 11 and 12, taking 4 + 2 + 2 + 0.
    assert!(state.unit_index(giant).is_none(), "Frames");
    // The printed north and south offsets of two both wrap to square 10.
    assert_eq!(state.avatar_of(1).unwrap().life, 16, "Frames");
}
