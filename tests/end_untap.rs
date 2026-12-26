use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![card("Firebolts"); 8],
        atlas: vec![card("Valley"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            15 => "Bonfire",
            16 | 17 => "Sinister Pond",
            _ => "Valley",
        };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn tap(state: &mut GameState, id: u16) {
    let index = state.unit_index(id).unwrap();
    state.units[index].tapped = true;
}

fn summon(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, player, sq, region).unwrap()
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn cast_minion(state: &mut GameState, registry: &StaticScriptRegistry, name: &str, sq: u8) -> u16 {
    let card = card(name);
    state.players[0].hand = vec![card];
    act(
        state,
        registry,
        Action::CastMinion {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
    );
    state
        .units
        .iter()
        .find(|unit| unit.card == card)
        .unwrap()
        .id
}

#[test]
fn played_belfry_untaps_nearby_allies_only_on_its_controllers_end_turn() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.players[0].hand = vec![card("Belfry")];
    act(
        &mut state,
        &registry,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let nearby = summon(&mut state, "Bosk Troll", 0, 12, Region::Surface);
    let below = summon(&mut state, "Hounds of Ondaros", 0, 6, Region::Underground);
    let far = summon(&mut state, "Bosk Troll", 0, 19, Region::Surface);
    let enemy = summon(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    let avatar = state.players[0].avatar_unit_id;
    for id in [nearby, below, far, enemy, avatar] {
        tap(&mut state, id);
    }
    let enemy_slot = state.unit_index(enemy).unwrap();
    state.units[enemy_slot].skip_untap = true;

    let trace = act(&mut state, &registry, Action::EndTurn);
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == card("Belfry") && hit.hook_kind == HookKind::EndOfTurn)
    );
    assert!(!unit(&state, nearby).tapped && !unit(&state, avatar).tapped);
    assert!(
        [below, far, enemy]
            .into_iter()
            .all(|id| unit(&state, id).tapped)
    );

    state.phase = Phase::Main;
    tap(&mut state, enemy);
    let enemy_slot = state.unit_index(enemy).unwrap();
    state.units[enemy_slot].skip_untap = true;
    let trace = act(&mut state, &registry, Action::EndTurn);
    assert!(trace.iter().all(|hit| hit.card != card("Belfry")));
    assert!(unit(&state, enemy).tapped && unit(&state, enemy).skip_untap);
}

#[test]
fn valkyries_and_self_untappers_resolve_through_the_shared_end_trigger_order() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let valkyries = cast_minion(&mut state, &registry, "Silver Valkyries", 6);
    let malakhim = cast_minion(&mut state, &registry, "Malakhim", 12);
    let gaheris = cast_minion(&mut state, &registry, "Sir Gaheris", 14);
    let same = summon(&mut state, "Bosk Troll", 0, 6, Region::Surface);
    let below = summon(&mut state, "Hounds of Ondaros", 0, 6, Region::Underground);
    let nearby = summon(&mut state, "Bosk Troll", 0, 7, Region::Surface);
    let others = [valkyries, malakhim, gaheris, same, below, nearby];
    for id in others {
        tap(&mut state, id);
    }

    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.turn, 5);
    let order = |source_id| Action::OrderEndTrigger { source_id };
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [valkyries, malakhim, gaheris].map(order),
    );
    act(&mut state, &registry, order(gaheris));
    assert!(others.into_iter().all(|id| unit(&state, id).tapped));
    let trace = act(&mut state, &registry, order(malakhim));
    let fired: Vec<_> = trace
        .iter()
        .filter(|hit| hit.hook_kind == HookKind::EndOfTurn)
        .map(|hit| hit.card)
        .collect();
    assert_eq!(
        fired,
        ["Sir Gaheris", "Malakhim", "Silver Valkyries"].map(card)
    );
    assert!(
        [valkyries, malakhim, gaheris, same]
            .into_iter()
            .all(|id| !unit(&state, id).tapped)
    );
    assert!(
        [below, nearby]
            .into_iter()
            .all(|id| unit(&state, id).tapped)
    );
    assert_eq!(state.turn, 6);
}

#[test]
fn end_turn_untap_respects_rhitta_and_consumes_a_next_untap_skip_only_when_attempted() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let gaheris = cast_minion(&mut state, &registry, "Sir Gaheris", 14);
    tap(&mut state, gaheris);
    let index = state.unit_index(gaheris).unwrap();
    state.units[index].skip_untap = true;
    let mut blocked = state.clone();
    summon(
        &mut blocked,
        "Rhitta Gawr of Snowdonia",
        1,
        8,
        Region::Surface,
    );

    act(&mut state, &registry, Action::EndTurn);
    assert!(unit(&state, gaheris).tapped);
    assert!(!unit(&state, gaheris).skip_untap);
    act(&mut blocked, &registry, Action::EndTurn);
    assert!(unit(&blocked, gaheris).tapped && unit(&blocked, gaheris).skip_untap);
}
