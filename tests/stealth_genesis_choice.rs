use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = if sq <= 1 { "Sinister Pond" } else { "Valley" };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn act(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(state, 0, &registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, 0, action, &registry, &mut trace).unwrap();
    trace
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, region: Region) -> u16 {
    summon_token_at(state, name, owner, sq, region).unwrap()
}

fn choice(unit_id: Option<u16>) -> Action {
    Action::ChooseEntity { entity_id: unit_id }
}

fn stealth(state: &GameState, id: u16) -> bool {
    state.units[state.unit_index(id).unwrap()].stealth
}

#[test]
fn treetop_hideout_offers_an_optional_untargeted_choice_at_both_levels() {
    let mut state = realm();
    let surface = put(&mut state, "Foot Soldier", 0, 6, Region::Surface);
    let buried = put(&mut state, "Pit Vipers", 0, 7, Region::Underground);
    let enemy = put(&mut state, "Foot Soldier", 1, 8, Region::Surface);
    put(&mut state, "Foot Soldier", 0, 19, Region::Surface);
    let slot = state.unit_index(buried).unwrap();
    state.units[slot].ward = true;
    state.sites[7] = None;
    state.players[0].hand = vec![card("Treetop Hideout")];
    let trace = act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    let source = card("Treetop Hideout");
    assert!(
        trace
            .iter()
            .any(|hit| hit.card == source && hit.hook_kind == HookKind::Genesis)
    );

    let registry = StaticScriptRegistry::build();
    let expected = [choice(Some(surface)), choice(Some(buried)), choice(None)];
    assert_eq!(expand_actions_with(&state, 0, &registry), expected);
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        expected
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert_eq!(state.pending_genesis_stealth_source(), Some(source));
    let waiting = format!("{state:?}");
    for (seat, response) in [(1, expected[0]), (0, choice(Some(enemy)))] {
        assert!(
            apply_action_with::<false, _>(&mut state, seat, response, &registry, &mut Vec::new())
                .is_err()
        );
        assert_eq!(format!("{state:?}"), waiting);
    }

    let mut declined = state.clone();
    act(&mut declined, choice(None));
    assert!(!declined.has_pending_response());
    assert!(!stealth(&declined, surface) && !stealth(&declined, buried));
    act(&mut state, choice(Some(buried)));
    assert!(!state.has_pending_response());
    assert!(stealth(&state, buried) && !stealth(&state, surface));
    assert!(state.units[slot].ward);
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            choice(Some(buried)),
            &registry,
            &mut Vec::new()
        )
        .is_err()
    );
}

#[test]
fn swindler_troupe_requires_another_ally_and_returns_to_ordered_site_entry() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Bottomless Pit"), 0, 7));
    let ally = put(&mut state, "Foot Soldier", 0, 6, Region::Surface);
    let buried = put(&mut state, "Pit Vipers", 0, 8, Region::Underground);
    let tyrant = put(&mut state, "Hunting Party", 1, 11, Region::Surface);
    state.players[0].hand = vec![card("Swindler Troupe")];
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 7,
        region: Region::Surface,
    };
    act(&mut state, cast);
    let source = state.realm
        .units
        .iter()
        .find(|unit| unit.card == card("Swindler Troupe"))
        .unwrap()
        .id;
    act(&mut state, Action::OrderGenesis { unit_id: source });

    let registry = StaticScriptRegistry::build();
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [choice(Some(ally))]
    );
    let waiting = format!("{state:?}");
    for invalid in [
        choice(None),
        choice(Some(source)),
        choice(Some(buried)),
        choice(Some(tyrant)),
    ] {
        assert!(
            apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut Vec::new())
                .is_err()
        );
        assert_eq!(format!("{state:?}"), waiting);
    }

    let mut exact = state.clone();
    act(&mut exact, choice(Some(ally)));
    assert!(!exact.has_pending_response());
    assert!(exact.unit_index(source).is_none());
    assert_eq!(
        exact.players[0].cemetery.as_slice(),
        &[card("Swindler Troupe")]
    );
    assert!(
        !stealth(&exact, ally),
        "the continuous Hunting Party effect takes precedence"
    );
    state.remove_unit(state.unit_index(tyrant).unwrap());
    act(&mut state, choice(Some(ally)));
    assert!(!state.has_pending_response());
    assert!(stealth(&state, ally));
    assert!(state.unit_index(source).is_none());
}

#[test]
fn stealth_genesis_finishes_without_a_choice_when_only_the_source_and_avatars_are_nearby() {
    let mut state = realm();
    state.players[0].hand = vec![card("Swindler Troupe")];
    act(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    assert!(!state.has_pending_response());
    let source = state.realm
        .units
        .iter()
        .find(|unit| unit.card == card("Swindler Troupe"))
        .unwrap();
    assert!(!source.stealth);

    state.realm.sites[3] = None;
    state.remove_unit(state.unit_index(source.id).unwrap());
    state.players[0].hand = vec![card("Treetop Hideout")];
    act(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    assert!(!state.has_pending_response());
}
