use sorcery_engine::engine::Activation;
use sorcery_engine::{
    StaticScriptRegistry,
    actions::expand_actions_without_hooks,
    cards::{Keywords, card_by_name},
    ecs::query::{View, validate_world},
    effects::{banish_minion, move_unit_to, summon_token_at},
    engine::{Action, DeckSpec, apply_action_with, apply_action_without_hooks, check_state_based, create_game_with_first},
    grid::Region,
    state::{Artifact, GameState, Phase, Site},
};
fn card(name: &str) -> sorcery_engine::cards::CardId {
    card_by_name(name).unwrap()
}
fn setup() -> (GameState, u16) {
    let deck = DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut s = create_game_with_first([deck.clone(), deck], 42, 0);
    s.turn = 4;
    s.phase = Phase::Main;
    for sq in 0..20 {
        s.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    let id = s.alloc_id();
    s.artifacts.push(Artifact {
        id,
        card: card("Sword and Shield"),
        owner: 1,
        controller: 1,
        sq: 6,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 2,
    });
    (s, id)
}
#[test]
fn factory_preserves_identity_and_grants_own_bearer_power_once() {
    let (mut s, id) = setup();
    for sq in [5, 7] {
        s.sites[sq] = Some(Site::played(card("Infusion Factory"), 0, sq as u8));
    }
    check_state_based(&mut s);
    let u = &s.units[s.unit_index(id).unwrap()];
    assert_eq!(s.unit_power(u), 4);
    assert!(s.unit_keywords(u).has(Keywords::AUTOMATON));
    assert!(s.artifacts.is_empty());
    validate_world(View::new(&s)).unwrap();
    s.sites[5] = Some(Site::played(card("Spire"), 0, 5));
    check_state_based(&mut s);
    assert!(s.unit_index(id).is_some());
    move_unit_to(&mut s, id, 16, Region::Surface);
    check_state_based(&mut s);
    assert!(s.unit_index(id).is_none());
    assert_eq!(s.artifacts.len(), 1);
    assert_eq!(
        (s.artifacts[0].id, s.artifacts[0].sq, s.artifacts[0].facing),
        (id, 16, 2)
    );
    validate_world(View::new(&s)).unwrap();
}
#[test]
fn possession_detaches_a_carried_artifact_and_expires_when_source_leaves() {
    let (mut s, id) = setup();
    let source = summon_token_at(&mut s, "Grösse Poltergeist", 0, 7, Region::Surface).unwrap();
    let bearer = summon_token_at(&mut s, "Foot Soldier", 1, 6, Region::Surface).unwrap();
    s.artifacts[0].carried_by = Some(bearer);
    let a = Action::ActivateAbility {
        source_id: source,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(id) },
    };
    assert!(!expand_actions_without_hooks(&s, 0).contains(&a));
    let slot = s.unit_index(source).unwrap();
    s.units[slot].entered_turn = 1;
    s.units[slot].stealth = true;
    assert!(expand_actions_without_hooks(&s, 0).contains(&a));
    assert!(s.units[slot].stealth);
    apply_action_without_hooks(&mut s, 0, a).unwrap();
    let ghost = &s.units[s.unit_index(source).unwrap()];
    assert!(ghost.tapped);
    assert!(!ghost.stealth);
    assert!(apply_action_without_hooks(&mut s, 0, a).is_err());
    let u = &s.units[s.unit_index(id).unwrap()];
    assert_eq!((u.owner, u.controller, u.carried_by), (1, 0, None));
    assert_eq!(s.unit_power(u), i16::from(u.card.def().cost.unwrap()) + 2);
    s.sites[5] = Some(Site::played(card("Infusion Factory"), 0, 5));
    banish_minion(&mut s, source, false);
    check_state_based(&mut s);
    let u = &s.units[s.unit_index(id).unwrap()];
    assert_eq!(u.controller, 1);
    assert_eq!(s.unit_power(u), 4);
    s.sites[5] = Some(Site::played(card("Spire"), 0, 5));
    check_state_based(&mut s);
    assert_eq!(s.artifacts.len(), 1);
    assert_eq!((s.artifacts[0].id, s.artifacts[0].carried_by), (id, None));
    validate_world(View::new(&s)).unwrap();
}

#[test]
fn realm_tracks_one_primary_form_per_branch() {
    use sorcery_engine::ecs::world::{Entity, EntityId};
    let (original, raw) = setup();
    let id = EntityId::try_from(raw).unwrap();
    let mut branch = original.clone();
    branch.sites[5] = Some(Site::played(card("Infusion Factory"), 0, 5));
    check_state_based(&mut branch);
    let live = branch.realm.entity(id).unwrap();
    assert!(matches!(live, Entity::Unit(_)));
    assert_eq!(live.owner(), 1);
    assert_eq!(live.squares(), 1 << 6);
    assert_eq!(branch.realm.entities().filter(|e| e.id() == raw).count(), 1);
    assert_eq!(branch.realm.controller(id), Some(1));
    assert_eq!(original.realm.controller(id), None);
    branch.clone_from(&original);
    assert!(matches!(branch.realm.entity(id), Some(Entity::Artifact(_))));
    assert_eq!(branch.realm.controller(id), None);
    validate_world(View::new(&branch)).unwrap();
}

/// Whoever carried an artifact controlled it only as its bearer. As a minion it has no bearer.
#[test]
fn an_animated_artifact_belongs_to_its_conjurer_whoever_carried_it() {
    for conjurer in [0, 1] {
        for taken in ["picked up", "snatched"] {
            let (mut s, id) = setup();
            s.artifacts[0].controller = conjurer;
            s.active_player = 0;
            let thief = if taken == "picked up" { "Foot Soldier" } else { "Lord of Greed" };
            let bearer = summon_token_at(&mut s, thief, 0, 6, Region::Surface).unwrap();
            if taken == "picked up" {
                apply_action_without_hooks(&mut s, 0, Action::PickUp { unit_id: bearer, artifact_id: id }).unwrap();
            } else {
                for player in 0..2 {
                    s.players[player].spellbook = vec![card("Foot Soldier"); 5].into();
                }
                apply_action_with::<false, _>(&mut s, 0, Action::EndTurn, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
            }
            assert_eq!(s.artifacts[0].carried_by, Some(bearer), "{taken}");
            assert_eq!(s.realm.controller(id.try_into().unwrap()), Some(0), "its bearer's side controls it");
            s.sites[5] = Some(Site::played(card("Infusion Factory"), 0, 5));
            check_state_based(&mut s);
            let u = &s.units[s.unit_index(id).unwrap()];
            assert_eq!((u.owner, u.controller, u.carried_by), (1, conjurer, None), "{taken}");
        }
    }
}
