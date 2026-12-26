use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{HookKind, TraceHit};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(spell: &str, deck: &[&str]) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 11, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card(if sq <= 2 { "Spire" } else { "Valley" }),
            0,
            sq as u8,
        ));
    }
    state.players[0].hand.push(card(spell));
    state.players[0]
        .spellbook
        .extend(deck.iter().map(|name| card(name)));
    state
}

#[track_caller]
fn act(state: &mut GameState, action: Action, registry: &StaticScriptRegistry) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = vec![];
    apply_action_with::<true, _>(state, 0, action, registry, &mut trace).unwrap();
    trace
}

fn magic(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn choose(card: Option<CardId>) -> Action {
    Action::ChooseCard { card }
}

#[test]
fn call_to_war_privately_offers_exceptional_mortals_and_settles_after_the_reply() {
    let registry = StaticScriptRegistry::build();
    let target = card("House Arn Bannerman");
    let mut state = realm(
        "Call to War",
        &[
            "Field Laborers",
            "House Arn Bannerman",
            "House Arn Bannerman",
            "Bluecap Knockers",
        ],
    );
    let cast = magic(&state);
    act(&mut state, cast, &registry);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [choose(Some(target)), choose(None)]
    );
    assert!(state.players[0].cemetery.is_empty());

    let opposing = 1u8.try_into().unwrap();
    let before = observe_for_policy(&state, opposing, &registry);
    assert!(before.visible_choices.is_empty());
    assert!(before.players[0].revealed_hand.is_empty());
    let mut other_pile = realm(
        "Call to War",
        &[
            "Field Laborers",
            "Demon Hunter",
            "Demon Hunter",
            "Bluecap Knockers",
        ],
    );
    let alternative_cast = magic(&other_pile);
    act(&mut other_pile, alternative_cast, &registry);
    assert_eq!(
        expand_actions_with(&other_pile, 0, &registry),
        [choose(Some(card("Demon Hunter"))), choose(None)]
    );
    assert_eq!(before, observe_for_policy(&other_pile, opposing, &registry));

    let snapshot = format!("{state:?}");
    for (player, invalid) in [
        (1, choose(Some(target))),
        (0, choose(Some(card("Field Laborers")))),
        (0, Action::ChooseLookedDeckCard { slot: 0 }),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), snapshot);
    }

    let mut decline = state.clone();
    let old_seed = decline.seed;
    act(&mut decline, choose(None), &registry);
    assert!(decline.players[0].hand.is_empty());
    assert_ne!(decline.seed, old_seed);
    assert_eq!(
        decline.players[0].cemetery.as_slice(),
        [card("Call to War")]
    );

    let trace = act(&mut state, choose(Some(target)), &registry);
    assert_eq!(state.players[0].hand.as_slice(), [target]);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Call to War")]);
    assert_eq!(
        state.players[0]
            .spellbook
            .iter()
            .filter(|&&card| card == target)
            .count(),
        1
    );
    assert_eq!(
        observe_for_policy(&state, opposing, &registry).players[0].revealed_hand,
        [target]
    );
    assert!(trace.iter().any(|hit| hit.card == target
        && hit.hook_kind
            == HookKind::SearchReveal {
                source: card("Call to War")
            }));
    assert!(!state.has_pending_response());
}

#[test]
fn highland_princess_resolves_its_search_before_arrival_and_preserves_the_found_artifact() {
    let registry = StaticScriptRegistry::build();
    let princess = card("Highland Princess");
    let core = card("Amethyst Core");
    let mut state = realm(
        "Highland Princess",
        &["Sword and Shield", "Amethyst Core", "Zap!"],
    );
    state.sites[7] = Some(Site::played(card("Bottomless Pit"), 0, 7));
    act(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
        &registry,
    );
    let unit_id = state.units.iter().find(|unit| unit.card == princess).unwrap().id;
    act(&mut state, Action::OrderGenesis { unit_id }, &registry);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [choose(Some(core)), choose(None)]
    );
    assert!(state.players[0].cemetery.is_empty());
    let trace = act(&mut state, choose(Some(core)), &registry);
    assert_eq!(state.players[0].hand.as_slice(), [core]);
    assert_eq!(state.players[0].cemetery.as_slice(), [princess]);
    assert!(!state.units.iter().any(|unit| unit.card == princess));
    assert!(!state.has_pending_response());
    let reveal = trace
        .iter()
        .position(|hit| hit.hook_kind == HookKind::SearchReveal { source: princess })
        .unwrap();
    let arrival = trace
        .iter()
        .position(|hit| {
            hit.card == card("Bottomless Pit") && hit.hook_kind == HookKind::SiteEntry
        })
        .unwrap();
    assert!(reveal < arrival);
}

#[test]
fn haystack_limits_opposing_spellbook_searches_to_the_top_three_cards() {
    let registry = StaticScriptRegistry::build();
    let deep = card("House Arn Bannerman");
    let near = card("Demon Hunter");
    let deck = ["House Arn Bannerman", "Demon Hunter", "Bosk Troll", "Zap!"];
    let mut state = realm("Call to War", &deck);
    state.sites[19] = Some(Site::played(card("Haystack"), 1, 19));

    let mut own = state.clone();
    own.sites[19].as_mut().unwrap().controller = 0;
    let cast = magic(&own);
    act(&mut own, cast, &registry);
    assert_eq!(
        expand_actions_with(&own, 0, &registry),
        [choose(Some(deep)), choose(Some(near)), choose(None)]
    );

    let cast = magic(&state);
    act(&mut state, cast, &registry);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [choose(Some(near)), choose(None)]
    );
    assert!(
        apply_action_with::<true, _>(&mut state, 0, choose(Some(deep)), &registry, &mut vec![])
            .is_err()
    );
    act(&mut state, choose(Some(near)), &registry);
    assert_eq!(state.players[0].hand.as_slice(), [near]);
    assert!(state.players[0].spellbook.contains(&deep));

    let mut ordinary = realm(
        "Common Sense",
        &[
            "Field Laborers",
            "Zap!",
            "House Arn Bannerman",
            "Demon Hunter",
        ],
    );
    ordinary.sites[19] = Some(Site::played(card("Haystack"), 1, 19));
    let cast = magic(&ordinary);
    act(&mut ordinary, cast, &registry);
    assert_eq!(
        expand_actions_with(&ordinary, 0, &registry),
        [
            Action::ChooseCard {
                card: Some(card("Zap!"))
            },
            Action::ChooseCard { card: None },
        ]
    );
}
