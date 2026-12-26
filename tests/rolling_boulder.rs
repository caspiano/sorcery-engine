use sorcery_engine::engine::Activation;
use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(format: GameFormat) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
    });
    let mut state = create_game_in_format(decks, 1, 0, format);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state
}

fn act(
    state: &mut GameState,
    action: Action,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    apply_action_with::<true, _>(state, 0, action, &StaticScriptRegistry::build(), trace)
}

fn artifact(state: &mut GameState, name: &str, sq: u8, owner: u8, carried_by: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq,
        region: Region::Surface,
        carried_by,
        facing: 0,
        tapped: false,
    });
    id
}

fn push(artifact_id: u16, unit_id: u16) -> Action {
    Action::activate(artifact_id, Activation::Push {
        pusher_id: unit_id,
        direction: CardinalDirection::East,
    })
}

fn spring(region: Region) -> Action {
    Action::SpringDirectionalTrap {
        sq: 6,
        direction: CardinalDirection::East,
        region,
    }
}

fn install_trap(state: &mut GameState, trace: &mut Vec<TraceHit>) {
    state.sites[6] = None;
    state.players[0].hand.push(card("Bouldermaw"));
    act(state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 }, trace).unwrap();
}

fn decline() -> Action {
    Action::SpringTrap {
        sq: 6,
        target_sq: None,
        target_unit: None,
    }
}

fn offers(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, 0, &StaticScriptRegistry::build())
}

fn unit_damage(state: &GameState, id: u16) -> i16 {
    state.units[state.unit_index(id).unwrap()].damage
}

#[test]
fn normal_boulder_spares_its_pusher_detaches_from_an_enemy_and_stays_in_its_region() {
    let mut state = realm(GameFormat::Constructed);
    let mut trace = Vec::new();
    state.sites[8] = None;
    let pusher = summon_token_at(&mut state, "Foot Soldier", 0, 5, Region::Surface).unwrap();
    let bearer =
        summon_token_at(&mut state, "Greater Blood Demon", 1, 5, Region::Surface).unwrap();
    let on_path =
        summon_token_at(&mut state, "Greater Blood Demon", 0, 7, Region::Surface).unwrap();
    let beyond_void =
        summon_token_at(&mut state, "Greater Blood Demon", 1, 9, Region::Surface).unwrap();
    let beneath = summon_token_at(&mut state, "Entombed", 1, 6, Region::Underground).unwrap();
    let boulder = artifact(&mut state, "Rolling Boulder", 5, 1, Some(bearer));
    let action = push(boulder, pusher);
    assert!(!offers(&state).contains(&action));
    assert!(act(&mut state, action, &mut trace).is_err());
    let index = state.unit_index(pusher).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::CHARGE;
    let observed = observe_for_policy(
        &state,
        0u8.try_into().unwrap(),
        &StaticScriptRegistry::build(),
    );
    assert!(observed.visible_choices.contains(&action));

    act(&mut state, action, &mut trace).unwrap();
    let boulder = state
        .artifacts
        .iter()
        .find(|artifact| artifact.id == boulder)
        .unwrap();
    assert_eq!(
        (
            boulder.sq,
            boulder.carried_by,
            boulder.owner,
            boulder.region
        ),
        (7, None, 1, Region::Surface)
    );
    assert!(state.units[state.unit_index(pusher).unwrap()].tapped);
    assert_eq!(unit_damage(&state, pusher), 0);
    assert_eq!(unit_damage(&state, bearer), 4);
    assert_eq!(unit_damage(&state, on_path), 4);
    assert_eq!(unit_damage(&state, beyond_void), 0);
    assert_eq!(unit_damage(&state, beneath), 0);
}

#[test]
fn magellan_boulder_completes_a_circuit_and_damages_each_unit_once() {
    let mut state = realm(GameFormat::Constructed);
    let mut trace = Vec::new();
    let pusher = summon_token_at(&mut state, "Foot Soldier", 0, 6, Region::Surface).unwrap();
    let slot = state.unit_index(pusher).unwrap();
    state.units[slot].entered_turn = 1;
    let giant = summon_token_at(&mut state, "Mountain Giant", 1, 6, Region::Surface).unwrap();
    let at_origin =
        summon_token_at(&mut state, "Greater Blood Demon", 1, 6, Region::Surface).unwrap();
    let across_edge =
        summon_token_at(&mut state, "Greater Blood Demon", 1, 5, Region::Surface).unwrap();
    let boulder = artifact(&mut state, "Rolling Boulder", 6, 0, Some(pusher));
    artifact(&mut state, "Magellan Globe", 11, 0, None);
    act(&mut state, push(boulder, pusher), &mut trace).unwrap();

    assert_eq!(state.artifacts[0].sq, 6);
    assert_eq!(state.artifacts[0].carried_by, None);
    assert_eq!(unit_damage(&state, giant), 4);
    assert_eq!(unit_damage(&state, at_origin), 4);
    assert_eq!(unit_damage(&state, across_edge), 4);
    assert_eq!(
        trace
            .iter()
            .filter(|hit| matches!(hit.hook_kind, HookKind::ArtifactStep { .. }))
            .count(),
        5
    );
}

#[test]
fn bouldermaw_spends_six_moves_one_physical_card_and_rolls_underground_without_a_pusher() {
    let mut state = realm(GameFormat::Constructed);
    let mut trace = Vec::new();
    state.players[0]
        .collection
        .extend([card("Rolling Boulder"), card("Rolling Boulder")]);
    install_trap(&mut state, &mut trace);
    state.sites[8] = Some(Site::played(card("Stream"), 0, 8));
    let source = summon_token_at(&mut state, "Entombed", 0, 6, Region::Underground).unwrap();
    let neighbor = summon_token_at(&mut state, "Entombed", 1, 7, Region::Underground).unwrap();
    let over = summon_token_at(&mut state, "Foot Soldier", 1, 6, Region::Surface).unwrap();
    let mana = state.available_mana(0);
    assert!(offers(&state).contains(&spring(Region::Underground)));
    assert!(!offers(&state).contains(&spring(Region::Underwater)));
    assert!(act(&mut state, spring(Region::Underwater), &mut trace).is_err());
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(state.players[0].collection.len(), 2);
    assert!(state.sites[6].unwrap().face_down.is_some());

    act(&mut state, spring(Region::Underground), &mut trace).unwrap();
    assert_eq!(state.available_mana(0), mana - 6);
    assert_eq!(
        state.players[0].collection.as_slice(),
        &[card("Rolling Boulder")]
    );
    assert!(state.unit_index(source).is_none());
    assert!(state.unit_index(neighbor).is_none());
    assert_eq!(unit_damage(&state, over), 0);
    assert_eq!(state.sites[6].unwrap().card, card("Bouldermaw"));
    let rock = state.artifacts[0];
    assert_eq!(
        (rock.card, rock.owner, rock.sq, rock.region),
        (card("Rolling Boulder"), 0, 7, Region::Underground)
    );
    assert!(!trace.iter().any(|hit| hit.card == card("Rolling Boulder")
        && matches!(hit.hook_kind, HookKind::Cast | HookKind::SpellCast)));
}

#[test]
fn bouldermaw_waits_for_prevention_without_repeating_its_collection_transfer() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = StaticScriptRegistry::build();
    let mut state = realm(GameFormat::Constructed);
    let mut trace = Vec::new();
    state.players[0]
        .collection
        .extend([card("Rolling Boulder"); 2]);
    install_trap(&mut state, &mut trace);
    let turtle = summon_token_at(&mut state, "Tufted Turtles", 1, 7, Region::Surface).unwrap();
    let index = state.unit_index(turtle).unwrap();
    state.units[index].ward = true;
    let other = summon_token_at(&mut state, "Foot Soldier", 1, 8, Region::Surface).unwrap();
    let mana = state.available_mana(0);
    act(&mut state, spring(Region::Surface), &mut trace).unwrap();
    assert_eq!(state.available_mana(0), mana - 6);
    assert_eq!(state.sites[6].unwrap().card, card("Bouldermaw"));
    assert_eq!(
        state.players[0].collection.as_slice(),
        &[card("Rolling Boulder")]
    );
    assert_eq!(state.artifacts[0].sq, 9);
    assert_eq!(unit_damage(&state, other), 0);

    let options = [DamagePrevention::Spend(PreventionKind::Printed), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    for (reply, ward) in options.into_iter().zip([true, false]) {
        let mut branch = state.clone();
        apply_action_with::<true, _>(&mut branch, 1, reply, &registry, &mut trace).unwrap();
        assert!(branch.unit_index(other).is_none());
        assert_eq!(branch.units[branch.unit_index(turtle).unwrap()].ward, ward);
        assert_eq!(
            branch.players[0].collection.as_slice(),
            &[card("Rolling Boulder")]
        );
        assert_eq!(branch.artifacts.len(), 1);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn bouldermaw_uses_named_limited_access_and_can_decline_the_bureau_fee() {
    for (format, physical) in [
        (GameFormat::Constructed, true),
        (GameFormat::Constructed, false),
        (GameFormat::Limited, false),
    ] {
        let mut state = realm(format);
        let mut trace = Vec::new();
        if physical {
            state.players[0].collection.push(card("Rolling Boulder"));
        }
        state.sites[0] = Some(Site::played(card("Bureau of Occult Control"), 0, 0));
        install_trap(&mut state, &mut trace);
        let mana = state.available_mana(0);
        let conjure = spring(Region::Surface);
        assert_eq!(
            offers(&state).contains(&conjure),
            physical || format == GameFormat::Limited
        );
        assert!(offers(&state).contains(&decline()));
        let mut decline_branch = state.clone();
        act(&mut decline_branch, decline(), &mut trace).unwrap();
        assert!(decline_branch.artifacts.is_empty());
        assert_eq!(decline_branch.available_mana(0), mana - 6);
        assert_eq!(
            decline_branch.players[0].collection.len(),
            usize::from(physical)
        );
        assert_eq!(decline_branch.sites[6].unwrap().card, card("Bouldermaw"));

        if physical || format == GameFormat::Limited {
            let mut short = state.clone();
            for site in short.sites.iter_mut().skip(7).flatten() {
                site.controller = 1;
            }
            assert_eq!(short.available_mana(0), 7);
            assert!(!offers(&short).contains(&conjure));
            assert!(act(&mut short, conjure, &mut trace).is_err());
            assert_eq!(short.available_mana(0), 7);
            assert!(short.sites[6].unwrap().face_down.is_some());
            act(&mut state, conjure, &mut trace).unwrap();
            assert_eq!(state.available_mana(0), mana - 8);
            assert_eq!(state.artifacts[0].card, card("Rolling Boulder"));
            assert!(state.players[0].collection.is_empty());
        } else {
            assert!(act(&mut state, conjure, &mut trace).is_err());
            assert_eq!(state.available_mana(0), mana);
        }
    }
}
