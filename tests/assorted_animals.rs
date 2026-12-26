use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn setup_board(spellbook: Vec<CardId>) -> GameState {
    let decks = [
        DeckSpec {
            avatar: card("Sorcerer"),
            atlas: vec![card("Valley"); 4],
            spellbook,
            collection: vec![],
        },
        DeckSpec {
            avatar: card("Sorcerer"),
            atlas: vec![card("Valley"); 4],
            spellbook: vec![card("Bone Spear"); 4],
            collection: vec![],
        },
    ];
    let mut state = create_game_in_format(decks, 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    // Assorted Animals requires 2 Earth thresholds.
    state.sites[2] = Some(Site::played(card("Gnome Hollows"), 0, 2));
    state.sites[3] = Some(Site::played(card("Gnome Hollows"), 0, 3));
    state.gain_mana(0, 6);
    state
}

fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "expected action to be legal: {action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

#[test]
fn assorted_animals_finds_different_beasts_up_to_x_and_shuffles() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board(vec![
        card("Blood Ravens"),
        card("Blood Ravens"),
        card("Beast of Burden"),
        card("Brown Bears"),
        card("Bone Spear"),
        card("Cemetery Rats"),
    ]);
    state.players[0].hand.clear();
    state.players[0].hand.push(card("Assorted Animals"));
    state.players[0].spellbook = vec![
        card("Blood Ravens"),
        card("Blood Ravens"),
        card("Beast of Burden"),
        card("Brown Bears"),
        card("Bone Spear"),
        card("Cemetery Rats"),
    ]
    .into();

    let caster = state.players[0].avatar_unit_id;
    let cast_actions = expand_actions_with(&state, 0, &registry);
    assert!(cast_actions.contains(&Action::CastMagicWithX {
        hand_idx: 0,
        caster_id: caster,
        x: 3,
    }));
    assert!(!cast_actions.contains(&Action::CastMagicWithX {
        hand_idx: 0,
        caster_id: caster,
        x: 9,
    }));

    act(
        &mut state,
        0,
        Action::CastMagicWithX {
            hand_idx: 0,
            caster_id: caster,
            x: 3,
        },
        &registry,
    );

    // X=3 offers Blood Ravens (1), Beast of Burden (2), Cemetery Rats (1), and None; not Brown Bears (4) or Bone Spear.
    let offers = expand_actions_with(&state, 0, &registry);
    assert!(offers.contains(&Action::ChooseCard {
        card: Some(card("Beast of Burden")),
    }));
    assert!(offers.contains(&Action::ChooseCard {
        card: Some(card("Blood Ravens")),
    }));
    assert!(!offers.contains(&Action::ChooseCard {
        card: Some(card("Brown Bears")),
    }));
    assert!(!offers.contains(&Action::ChooseCard {
        card: Some(card("Bone Spear")),
    }));

    // Pick Beast of Burden (cost 2) -> remaining 1.
    act(
        &mut state,
        0,
        Action::ChooseCard {
            card: Some(card("Beast of Burden")),
        },
        &registry,
    );
    let offers_after_one = expand_actions_with(&state, 0, &registry);
    assert!(!offers_after_one.contains(&Action::ChooseCard {
        card: Some(card("Beast of Burden")),
    }));
    assert!(offers_after_one.contains(&Action::ChooseCard {
        card: Some(card("Blood Ravens")),
    }));
    assert!(offers_after_one.contains(&Action::ChooseCard {
        card: Some(card("Cemetery Rats")),
    }));

    // Pick Blood Ravens (cost 1) -> remaining 0, no 0-cost Beasts remain, so search finishes automatically!
    let trace = act(
        &mut state,
        0,
        Action::ChooseCard {
            card: Some(card("Blood Ravens")),
        },
        &registry,
    );
    assert!(trace.iter().any(|hit| {
        hit.card == card("Beast of Burden")
            && matches!(hit.hook_kind, HookKind::SearchReveal { source } if source == card("Assorted Animals"))
    }));
    assert!(trace.iter().any(|hit| {
        hit.card == card("Blood Ravens")
            && matches!(hit.hook_kind, HookKind::SearchReveal { source } if source == card("Assorted Animals"))
    }));
    assert_eq!(state.players[0].hand, vec![card("Beast of Burden"), card("Blood Ravens")]);
    assert_eq!(state.players[0].spellbook.len(), 4);
    assert!(state.players[0].cemetery.contains(&card("Assorted Animals")));
}

#[test]
fn assorted_animals_with_x_zero_and_early_decline_still_resolves() {
    let registry = StaticScriptRegistry::build();
    let mut state = setup_board(vec![card("Blood Ravens"); 4]);
    state.players[0].hand.clear();
    state.players[0].hand.push(card("Assorted Animals"));
    state.players[0].spellbook = vec![card("Blood Ravens"), card("Beast of Burden")].into();

    let caster = state.players[0].avatar_unit_id;
    act(
        &mut state,
        0,
        Action::CastMagicWithX {
            hand_idx: 0,
            caster_id: caster,
            x: 0,
        },
        &registry,
    );
    assert!(state.players[0].hand.is_empty());
    assert_eq!(state.players[0].spellbook.len(), 2);
    assert!(state.players[0].cemetery.contains(&card("Assorted Animals")));
}
