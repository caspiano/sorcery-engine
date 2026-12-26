use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![card("Bosk Troll"); 8],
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
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state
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

fn cast_artifact(
    state: &mut GameState,
    registry: &StaticScriptRegistry,
    name: &str,
    sq: u8,
) -> u16 {
    let card = card(name);
    state.players[usize::from(state.active_player)].hand = vec![card];
    act(
        state,
        registry,
        Action::CastArtifact {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
    );
    state.artifacts.last().unwrap().id
}

#[test]
fn obelisk_grants_ordered_triggers_to_its_silenced_site_and_still_funds_deaths_door() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let first = cast_artifact(&mut state, &registry, "Black Obelisk", 6);
    let second = cast_artifact(&mut state, &registry, "Black Obelisk", 6);
    let site = state.sites[6].as_mut().unwrap();
    site.controller = 1;
    site.silenced = true;
    let avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[avatar].life = 3;
    let mut unmodifiable = state.clone();
    unmodifiable.sites[6] = Some(Site::played(card("Bedrock"), 1, 6));

    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.avatar_of(1).unwrap().life, 3);
    assert_eq!(state.available_mana(1), 1);
    let options =
        [first, second].map(|artifact_id| Action::OrderStartArtifactTrigger { artifact_id });
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).visible_choices,
        options
    );
    assert!(
        apply_action_with::<false, _>(&mut state, 0, options[0], &registry, &mut vec![])
            .is_err()
    );
    let trace = act(&mut state, &registry, options[1]);
    assert_eq!(
        trace
            .iter()
            .filter(|hit| hit.hook_kind == HookKind::StartOfTurn)
            .map(|hit| (hit.card, hit.controller))
            .collect::<Vec<_>>(),
        [(card("Valley"), 1); 2]
    );
    let avatar = state.avatar_of(1).unwrap();
    assert!(avatar.deaths_door && avatar.life == 0);
    assert_ne!(state.phase, Phase::Over);
    assert_eq!(state.available_mana(1), 5);

    act(&mut unmodifiable, &registry, Action::EndTurn);
    assert_eq!(unmodifiable.avatar_of(1).unwrap().life, 3);
    assert_eq!(unmodifiable.available_mana(1), 1);
}

#[test]
fn nadir_seed_counts_live_unspent_mana_of_its_site_controller_only() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    cast_artifact(&mut state, &registry, "Nadir Seed", 6);
    state.sites[6].as_mut().unwrap().controller = 1;
    let trace = act(&mut state, &registry, Action::EndTurn);
    assert!(!trace.iter().any(|hit| hit.card == card("Nadir Seed")));
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    act(
        &mut state,
        &registry,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    state.gain_mana(1, 6);
    state.players[1].hand = vec![card("Bosk Troll")];
    act(
        &mut state,
        &registry,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    assert_eq!(state.available_mana(1), 5);
    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.avatar_of(1).unwrap().life, 15);
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
}

#[test]
fn blade_of_thorns_grants_power_forbids_drop_and_charges_life_through_ward() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 7, Region::Surface).unwrap();
    state.players[0].hand = vec![card("Blade of Thorns")];
    act(
        &mut state,
        &registry,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    );
    let artifact = state.artifacts[0];
    assert_eq!(artifact.carried_by, Some(bearer));
    let slot = state.unit_index(bearer).unwrap();
    assert_eq!(state.unit_attack(&state.units[slot]), 6);
    assert_eq!(state.unit_defence(&state.units[slot]), 6);
    let drop = Action::Drop {
        unit_id: bearer,
        artifact_id: artifact.id,
    };
    assert!(!expand_actions_with(&state, 0, &registry).contains(&drop));
    assert!(
        apply_action_with::<false, _>(&mut state, 0, drop, &registry, &mut vec![]).is_err()
    );
    let mut silenced = state.clone();
    silenced.sites[15] = Some(Site::played(card("Sinister Pond"), 0, 15));
    silenced.players[0].hand = vec![card("Acid Rain")];
    act(
        &mut silenced,
        &registry,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 7,
        },
    );
    let bearer_slot = silenced.unit_index(bearer).unwrap();
    assert_eq!(silenced.unit_attack(&silenced.units[bearer_slot]), 3);
    let mut carried = silenced.clone();
    let trace = act(&mut carried, &registry, Action::EndTurn);
    assert!(!trace.iter().any(|hit| hit.card == artifact.card));
    assert_eq!(carried.avatar_of(0).unwrap().life, 20);
    act(&mut silenced, &registry, drop);
    assert!(silenced.artifacts[0].carried_by.is_none());
    let index = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[index].life = 1;
    state.units[index].ward = true;

    let trace = act(&mut state, &registry, Action::EndTurn);
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == artifact.card && hit.hook_kind == HookKind::EndOfTurn)
    );
    let avatar = state.avatar_of(0).unwrap();
    assert!(avatar.ward && avatar.deaths_door && avatar.life == 0);
    assert_ne!(state.phase, Phase::Over);
    assert_eq!(state.artifacts[0].carried_by, Some(bearer));
}

#[test]
fn carried_treasure_offers_a_start_turn_exchange_before_drawing() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let bearer = state.players[1].avatar_unit_id;
    let sq = state.avatar_of(1).unwrap().sq;
    for name in ["Treasure", "Sword and Shield"] {
        sorcery_engine::effects::conjure_artifact_for(&mut state, name, 1, sq, Region::Surface, Some(bearer));
    }
    let source_id = state.artifacts[0].id;
    let payment = state.artifacts[1].id;
    let other = state.players[0].avatar_unit_id;
    let other_sq = state.avatar_of(0).unwrap().sq;
    sorcery_engine::effects::conjure_artifact_for(&mut state, "Treasure", 0, other_sq, Region::Surface, Some(other));
    let foreign = state.artifacts[2].id;
    let before = state.players[1].hand.len();
    act(&mut state, &registry, Action::EndTurn);
    let choose = |other_id| Action::ChooseArtifactPayment { source_id, other_id };
    let options = [choose(None), choose(Some(payment))];
    let chooser = 1u8.try_into().unwrap();
    let observer = 0u8.try_into().unwrap();
    assert_eq!(sorcery_engine::ecs::observation::observe(&state, chooser, &registry).visible_choices, options);
    assert!(sorcery_engine::ecs::observation::observe(&state, observer, &registry).visible_choices.is_empty());
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    assert_eq!(observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).visible_choices, options);
    for invalid in [source_id, foreign] {
        assert!(apply_action_with::<false, _>(&mut state, 1, choose(Some(invalid)), &registry, &mut vec![]).is_err());
    }
    for slot in [0, 1] {
        let mut stale = state.clone();
        stale.artifacts[slot].carried_by = Some(other);
        let mut trace = Vec::new();
        assert!(apply_action_with::<true, _>(&mut stale, 1, options[1], &registry, &mut trace).is_err());
        assert!(trace.is_empty());
        assert_eq!(stale.artifacts.len(), 3);
        assert_eq!(stale.players[1].hand.len(), before);
        assert_eq!(expand_actions_with(&stale, 1, &registry), options);
        act(&mut stale, &registry, options[0]);
    }
    let mut decline = state.clone();
    act(&mut decline, &registry, options[0]);
    assert_eq!(decline.artifacts.len(), 3);
    assert_eq!(decline.players[1].hand.len(), before);
    act(&mut state, &registry, options[1]);
    assert_eq!(state.artifacts.len(), 1);
    assert_eq!(state.artifacts[0].id, foreign);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Sword and Shield")]);
    assert_eq!(state.players[1].hand.len(), before + 1);
    act(&mut state, &registry, Action::DrawChoice { deck: DeckChoice::Atlas });
    assert_eq!(state.players[1].hand.len(), before + 2);
}

#[test]
fn two_treasures_pay_once_and_skip_the_departed_trigger() {
    let registry = StaticScriptRegistry::build();
    let mut s = realm();
    let bearer = s.players[1].avatar_unit_id;
    let sq = s.avatar_of(1).unwrap().sq;
    for _ in 0..2 {
        sorcery_engine::effects::conjure_artifact_for(&mut s, "Treasure", 1, sq, Region::Surface, Some(bearer));
    }
    let ids = [s.artifacts[0].id, s.artifacts[1].id];
    let before = s.players[1].hand.len();
    act(&mut s, &registry, Action::EndTurn);
    act(&mut s, &registry, Action::OrderStartArtifactTrigger { artifact_id: ids[0] });
    let payment = expand_actions_with(&s, 1, &registry).into_iter()
        .find(|a| matches!(a, Action::ChooseArtifactPayment { other_id: Some(_), .. })).unwrap();
    act(&mut s, &registry, payment);
    assert!(s.artifacts.is_empty());
    assert!(s.players[1].cemetery.is_empty());
    assert_eq!(s.players[1].hand.len(), before + 1);
    assert!(expand_actions_with(&s, 1, &registry).contains(&Action::DrawChoice { deck: DeckChoice::Atlas }));
}
