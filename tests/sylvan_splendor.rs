use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, Picks, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(registry: &StaticScriptRegistry) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, name, owner) in [
        (0, "Spire", 0),
        (1, "Spire", 1),
        (2, "Aqueduct", 0),
        (3, "Aqueduct", 0),
        (5, "Valley", 0),
        (6, "Valley", 0),
        (7, "Valley", 0),
        (8, "Valley", 1),
        (10, "Valley", 0),
        (11, "Forge", 0),
        (12, "Forge", 0),
        (13, "Valley", 1),
        (17, "Valley", 1),
        (18, "Valley", 1),
        (19, "Valley", 1),
    ] {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    state.gain_mana(0, 15);
    for (player, sq) in [(0, 6), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    cast_splendor(&mut state, registry);
    state
}

#[track_caller]
fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn cast_splendor(state: &mut GameState, registry: &StaticScriptRegistry) {
    state.players[0].hand.push(card("Sylvan Splendor"));
    act(
        state,
        0,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
        registry,
    );
}

fn artifact(state: &mut GameState, owner: u8, name: &str, sq: u8) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        owner,
        controller: owner,
        card: card(name),
        sq,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    id
}

fn cast_unit(sq: u8) -> Action {
    Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    }
}

#[test]
fn stacked_sylvan_splendors_draw_before_the_minion_and_pause_for_chains() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    cast_splendor(&mut state, &registry);
    let [first, second] = [state.auras[0].id, state.auras[1].id];
    artifact(&mut state, 1, "Chains of Prometheus", 8);
    let warriors = [6, 7]
        .map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
    let courser = card("Fine Courser");
    state.players[0].hand.push(courser);
    state.players[0]
        .spellbook
        .extend([card("Zap!"), card("Lash")]);
    act(&mut state, 0, cast_unit(7), &registry);
    let order = |source_id| Action::OrderCastReaction { source_id };
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [order(first), order(second)]
    );
    assert!(state.players[0].hand.is_empty());
    let trace = act(&mut state, 0, order(second), &registry);
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == card("Sylvan Splendor")
                && hit.hook_kind == HookKind::SpellCast)
    );
    assert!(!state.units.iter().any(|unit| unit.card == courser));
    assert_eq!(state.players[0].spellbook.len(), 1);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        warriors.map(|unit_id| Action::ChooseUnit { unit_id })
    );
    act(
        &mut state,
        0,
        Action::ChooseUnit {
            unit_id: warriors[0],
        },
        &registry,
    );
    assert!(
        warriors
            .into_iter()
            .all(|id| state.units[state.unit_index(id).unwrap()].tapped)
    );
    assert_eq!(
        state.players[0].hand.as_slice(),
        &[card("Lash"), card("Zap!")]
    );
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == courser && unit.sq == 7)
    );
    assert!(!state.has_pending_response());
}

#[test]
fn splendor_checks_cast_controller_subtype_and_site_including_omphalos_spells() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    state.players[0]
        .spellbook
        .extend([card("Zap!"), card("Lash")]);
    state.players[0].hand.extend([
        card("Fine Courser"),
        card("Common Cottagers"),
        card("Bluecap Knockers"),
    ]);
    let omphalos = artifact(&mut state, 0, "Algor Omphalos", 7);
    act(&mut state, 0, cast_unit(10), &registry);
    act(&mut state, 0, cast_unit(7), &registry);
    summon_token_at(&mut state, "Fine Courser", 0, 7, Region::Surface).unwrap();
    assert!(state.players[0].spellbook.len() == 2);
    act(
        &mut state,
        0,
        Action::CastMinionWithCaster {
            hand_idx: 0,
            caster_id: omphalos,
            sq: 7,
            region: Region::Surface,
        },
        &registry,
    );
    assert_eq!(state.players[0].hand.as_slice(), &[card("Lash")]);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == card("Bluecap Knockers"))
    );

    state.active_player = 1;
    state.sites[12] = Some(Site::played(card("Spire"), 1, 12));
    state.gain_mana(1, 5);
    state.players[1].hand.push(card("Fine Courser"));
    state.players[1].spellbook.push(card("Toolbox"));
    act(&mut state, 1, cast_unit(12), &registry);
    assert_eq!(state.players[0].spellbook.as_slice(), &[card("Zap!")]);
    assert_eq!(state.players[1].spellbook.as_slice(), &[card("Toolbox")]);
}

#[test]
fn an_undefended_site_is_successfully_attacked_even_when_the_strike_deals_nothing() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    cast_splendor(&mut state, &registry);
    state.active_player = 1;
    let attacker = state.players[1].avatar_unit_id;
    let index = state.unit_index(attacker).unwrap();
    state.units[index].sq = 7;
    state.units[index].power_mod = -1;
    assert_eq!(state.unit_attack(&state.units[index]), 0);
    let attack = Action::AttackSite {
        attacker_id: attacker,
        sq: 7,
    };
    let mut trace = act(&mut state, 1, attack, &registry);
    let pass = Action::Defend { units: Picks::NONE };
    if expand_actions_with(&state, 0, &registry).contains(&pass) {
        trace.extend(act(&mut state, 0, pass, &registry));
    }
    let orders = [state.auras[0].id, state.auras[1].id]
        .map(|aura_id| Action::OrderAttackedSiteAura { aura_id });
    assert_eq!(expand_actions_with(&state, 0, &registry), orders);
    trace.extend(act(&mut state, 0, orders[1], &registry));
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    assert!(state.auras.is_empty());
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Sylvan Splendor"); 2]
    );
    assert_eq!(
        trace
            .iter()
            .filter(|hit| hit.card == card("Sylvan Splendor"))
            .count(),
        2
    );
}

#[test]
fn a_successful_defense_of_the_site_leaves_sylvan_splendor_in_the_realm() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    state.active_player = 1;
    let attacker = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Bosk Troll", 0, 7, Region::Surface).unwrap();
    let attack_slot = state.unit_index(attacker).unwrap();
    let defend_slot = state.unit_index(defender).unwrap();
    state.units[attack_slot].entered_turn = 1;
    state.units[defend_slot].entered_turn = 1;
    act(
        &mut state,
        1,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 7,
        },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::Defend {
            units: [defender].into(),
        },
        &registry,
    );
    assert_eq!(state.auras[0].card, card("Sylvan Splendor"));
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    assert!(!state.has_pending_response());
}

#[test]
fn deckout_during_splendor_draw_cancels_the_paid_minion_before_it_enters() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    let minion = card("Fine Courser");
    state.players[0].hand.push(minion);
    act(&mut state, 0, cast_unit(7), &registry);
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert_eq!(state.players[0].cemetery.as_slice(), &[minion]);
    assert!(!state.units.iter().any(|unit| unit.card == minion));
    assert!(!state.has_pending_response());
}

#[test]
fn a_splendor_destroyed_by_an_earlier_cast_reaction_skips_its_declared_draw() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(&registry);
    let splendor = state.auras[0].id;
    let avatar = state.players[0].avatar_unit_id;
    let slot = state.unit_index(avatar).unwrap();
    state.units[slot].card = card("Enchantress");
    state.players[0].hand.push(card("Toolbox"));
    act(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::AnimateAura {
            aura_id: Some(splendor),
        },
        &registry,
    );
    let aura_slot = state.unit_index(splendor).unwrap();
    state.units[aura_slot].damage = 3;
    let ring = artifact(&mut state, 0, "Ring of Morrigan", 6);
    state
        .artifacts
        .iter_mut()
        .find(|row| row.id == ring)
        .unwrap()
        .carried_by = Some(avatar);
    state.players[0].hand.push(card("Fine Courser"));
    state.players[0].spellbook.push(card("Zap!"));
    act(&mut state, 0, cast_unit(7), &registry);
    act(
        &mut state,
        0,
        Action::OrderCastReaction { source_id: ring },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::ChooseTarget {
            target_id: Some(splendor),
        },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::OrderCastReaction {
            source_id: splendor,
        },
        &registry,
    );
    let trace = act(
        &mut state,
        0,
        Action::AnimateAura { aura_id: None },
        &registry,
    );
    assert!(
        !trace
            .iter()
            .any(|hit| hit.card == card("Sylvan Splendor")
                && hit.hook_kind == HookKind::SpellCast)
    );
    assert!(state.auras.is_empty());
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == card("Fine Courser"))
    );
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Sylvan Splendor")]
    );
    assert_eq!(state.players[0].spellbook.as_slice(), &[card("Zap!")]);
    assert!(!state.has_pending_response());
}
