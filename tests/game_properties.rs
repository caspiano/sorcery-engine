use proptest::prelude::*;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::{TraceHit, deal_damage_to_unit_id};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_with_first};
use sorcery_engine::engine::{check_state_based_with, draw_atlas, draw_spellbook};
use sorcery_engine::grid::{NUM_SQUARES, Region};
use sorcery_engine::state::{GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;
use std::collections::HashSet;

fn decks(swap: bool) -> [DeckSpec; 2] {
    let deck = |avatar, sites: [&str; 4], spells: [&str; 8]| DeckSpec {
        avatar: card_by_name(avatar).unwrap(),
        atlas: sites
            .into_iter()
            .cycle()
            .take(16)
            .map(|name| card_by_name(name).unwrap())
            .collect(),
        spellbook: spells
            .into_iter()
            .cycle()
            .take(32)
            .map(|name| card_by_name(name).unwrap())
            .collect(),
        collection: Vec::new(),
    };
    let mut decks = [
        deck(
            "Avatar of Fire",
            ["Valley", "Arid Desert", "Active Volcano", "River of Flame"],
            [
                "Firebolts",
                "Fireball",
                "Flaming Skull",
                "Bull Whip",
                "Field Laborers",
                "Bosk Troll",
                "Begone!",
                "Lightning Bolt",
            ],
        ),
        deck(
            "Sorcerer",
            ["Pond", "Valley", "Sinkhole", "Pristine Paradise"],
            [
                "Field Laborers",
                "Bosk Troll",
                "Apprentice Wizard",
                "Hellhounds",
                "Bull Whip",
                "Lightning Bolt",
                "Wave of Eviction",
                "Begone!",
            ],
        ),
    ];
    if swap {
        decks.swap(0, 1);
    }
    decks
}

fn check_entities(state: &GameState) -> Result<(), TestCaseError> {
    let board = sorcery_engine::ecs::query::BoardEvaluation::new(state);
    for player in [0, 1] {
        prop_assert_eq!(board.site_owner_mask(player), state.site_owner_mask(player));
    }
    for unit in &state.units {
        prop_assert_eq!(board.unit_keywords(unit), state.unit_keywords(unit));
        prop_assert_eq!(board.effective_stats(unit), state.effective_stats(unit));
    }

    let mut ids = HashSet::new();
    for id in state
        .units
        .iter()
        .map(|unit| unit.id)
        .chain(state.artifacts.iter().map(|artifact| artifact.id))
        .chain(state.auras.iter().map(|aura| aura.id))
    {
        prop_assert!(ids.insert(id), "duplicate live ID {id}");
    }
    for (id, carrier, sq, region) in state
        .units
        .iter()
        .map(|u| (u.id, u.carried_by, u.sq, u.region))
        .chain(
            state
                .artifacts
                .iter()
                .map(|a| (a.id, a.carried_by, a.sq, a.region)),
        )
    {
        if let Some(carrier) = carrier {
            let Some(index) = state.unit_index(carrier) else {
                return Err(TestCaseError::fail(format!(
                    "{id} references missing carrier {carrier}"
                )));
            };
            let unit = &state.units[index];
            prop_assert_ne!(id, carrier);
            prop_assert_eq!((sq, region), (unit.sq, unit.region));
        }
    }
    Ok(())
}

fn require_rejection(
    state: &GameState,
    registry: &StaticScriptRegistry,
    player: u8,
    action: Action,
) -> Result<(), TestCaseError> {
    let mut branch = state.clone();
    let mut trace = Vec::<TraceHit>::new();
    prop_assert!(
        apply_action_with::<true, _>(&mut branch, player, action, registry, &mut trace).is_err(),
        "player {player} unexpectedly executed {action:?}"
    );
    prop_assert!(trace.is_empty(), "rejected {action:?} emitted events");
    prop_assert!(
        format!("{branch:?}") == format!("{state:?}"),
        "rejected {action:?} mutated state"
    );
    Ok(())
}

fn play_generated_game(
    seed: u32,
    first: u8,
    swap: bool,
    choices: &[u16],
    check_every_action: bool,
) -> Result<(), TestCaseError> {
    let registry = StaticScriptRegistry::build();
    let decks = decks(swap);
    let mut state = create_game_with_first(decks.clone(), seed, first);
    let mut replay = (!check_every_action).then(|| create_game_with_first(decks, seed, first));
    let mut prefix = Vec::new();
    let setup = format!("seed {seed}, first player {first}, decks swapped {swap}");

    for &choice in choices {
        if state.phase == Phase::Over {
            break;
        }
        let player = if state.phase == Phase::Mulligan && state.players[first as usize].kept_hand {
            1 - first
        } else {
            state.action_player()
        };
        let actions = expand_actions_with(&state, player, &registry);
        prop_assert!(
            !actions.is_empty(),
            "{setup}, player {player}, after {prefix:?}"
        );

        if check_every_action {
            check_entities(&state)?;
            let before = format!("{state:?}");
            let sibling = state.clone();
            let invalid = if state.phase == Phase::Mulligan {
                Action::Mulligan {
                    count: 2,
                    indices: [0, 0, 0],
                }
            } else {
                Action::OrderDeathrite { unit_id: u16::MAX }
            };
            require_rejection(&state, &registry, player, invalid)
                .map_err(|err| TestCaseError::fail(format!("{setup}, after {prefix:?}: {err}")))?;
            if state.has_pending_response() {
                prop_assert!(expand_actions_with(&state, 1 - player, &registry).is_empty());
                require_rejection(&state, &registry, 1 - player, actions[0]).map_err(|err| {
                    TestCaseError::fail(format!("{setup}, after {prefix:?}: {err}"))
                })?;
            } else if state.phase == Phase::Main {
                let mut settled = state.clone();
                let mut trace = Vec::new();
                check_state_based_with::<true, _>(&mut settled, &registry, &mut trace);
                prop_assert!(
                    trace.is_empty() && format!("{settled:?}") == before,
                    "{setup}, state changed during settlement after {prefix:?}"
                );
            }

            for &action in &actions {
                let result = apply_action_with::<false, _>(
                    &mut state.clone(),
                    player,
                    action,
                    &registry,
                    &mut Vec::new(),
                );
                prop_assert_eq!(
                    result,
                    Ok(()),
                    "seed {}, player {}, action {:?}, after {:?}",
                    seed,
                    player,
                    action,
                    prefix
                );
            }
            prop_assert!(
                format!("{state:?}") == before && format!("{sibling:?}") == before,
                "{setup}, cloned branch leaked changes after {prefix:?}"
            );
        }

        // Give turn advancement a regular chance so traces reach developed boards.
        let action = if choice % 8 == 0 && actions.contains(&Action::EndTurn) {
            Action::EndTurn
        } else {
            actions[usize::from(choice) % actions.len()]
        };
        let mut fork = check_every_action.then(|| state.clone());
        prefix.push((player, action));
        let mut trace = Vec::new();
        let result =
            apply_action_with::<true, _>(&mut state, player, action, &registry, &mut trace);
        prop_assert_eq!(result, Ok(()), "{}, after {:?}", setup, prefix);

        if let Some(fork) = fork.as_mut() {
            let result =
                apply_action_with::<false, _>(fork, player, action, &registry, &mut Vec::new());
            prop_assert_eq!(result, Ok(()));
            prop_assert!(
                format!("{fork:?}") == format!("{state:?}"),
                "{setup}, clone successor diverged after {prefix:?}"
            );
        }

        if let Some(replay) = replay.as_mut() {
            let mut replay_trace = Vec::new();
            let result =
                apply_action_with::<true, _>(replay, player, action, &registry, &mut replay_trace);
            prop_assert_eq!(result, Ok(()), "replay {}, after {:?}", setup, prefix);
            let trace_fields = |hits: &[sorcery_engine::effects::TraceHit]| {
                hits.iter()
                    .map(|hit| (hit.card, hit.controller, hit.hook_kind))
                    .collect::<Vec<_>>()
            };
            prop_assert_eq!(
                trace_fields(&trace),
                trace_fields(&replay_trace),
                "seed {}, after {:?}",
                seed,
                prefix
            );
            // GameState's derived Debug includes the private queues and RNG state.
            prop_assert!(
                format!("{state:?}") == format!("{replay:?}"),
                "state diverged for {setup}, after {prefix:?}"
            );
        }
    }
    if state.phase == Phase::Over {
        for player in 0..2 {
            prop_assert!(expand_actions_with(&state, player, &registry).is_empty());
            for action in [
                Action::KeepHand,
                Action::EndTurn,
                Action::OrderDeathrite { unit_id: 0 },
            ] {
                require_rejection(&state, &registry, player, action)?;
            }
        }
    }
    Ok(())
}

proptest! {
    #[test]
    fn every_offered_action_executes_in_reachable_states(
        seed in any::<u32>(),
        first in 0u8..2,
        swap in any::<bool>(),
        choices in prop::collection::vec(any::<u16>(), 32..=96),
    ) {
        play_generated_game(seed, first, swap, &choices, true)?;
    }

    #[test]
    fn replay_reproduces_state_and_trace_after_each_action(
        seed in any::<u32>(),
        first in 0u8..2,
        swap in any::<bool>(),
        choices in prop::collection::vec(any::<u16>(), 32..=96),
    ) {
        play_generated_game(seed, first, swap, &choices, false)?;
    }
}

proptest! {
    #[test]
    fn draws_transfer_exactly_the_top_occurrences_and_empty_draws_end_the_game(
        seed in any::<u32>(),
        player in 0u8..2,
        atlas in any::<bool>(),
    ) {
        let registry = StaticScriptRegistry::build();
        let mut state = create_game_with_first(decks(false), seed, player);
        let p = &state.players[player as usize];
        let original_pile = if atlas { p.atlas.to_vec() } else { p.spellbook.to_vec() };
        let mut expected = p.hand.clone();
        let draw = if atlas { draw_atlas } else { draw_spellbook };
        let untouched = if atlas { p.spellbook.to_vec() } else { p.atlas.to_vec() };
        for (index, &card) in original_pile.iter().enumerate().rev() {
            draw(&mut state, player, 1);
            expected.push(card);
            let p = &state.players[player as usize];
            let (drawn_from, other) = if atlas {
                (p.atlas.as_slice(), p.spellbook.as_slice())
            } else {
                (p.spellbook.as_slice(), p.atlas.as_slice())
            };
            prop_assert_eq!(&p.hand, &expected);
            prop_assert_eq!(drawn_from, &original_pile[..index]);
            prop_assert_eq!(other, untouched.as_slice());
            prop_assert!(!state.decked_out);
        }
        draw(&mut state, player, 1);
        prop_assert_eq!(state.phase, Phase::Over);
        prop_assert_eq!(state.winner, Some(1 - player));
        prop_assert_eq!(&state.players[player as usize].hand, &expected);
        for candidate in 0..2 {
            prop_assert!(expand_actions_with(&state, candidate, &registry).is_empty());
            require_rejection(&state, &registry, candidate, Action::EndTurn)?;
        }
    }

    #[test]
    fn cast_and_death_transfer_one_minion_occurrence(seed in any::<u32>(), duplicates in 1usize..=8) {
        let registry = StaticScriptRegistry::build();
        let mut state = create_game_with_first(decks(false), seed, 0);
        state.phase = Phase::Main;
        state.turn = 3;
        let sq = state.avatar_of(0).unwrap().sq;
        let valley = card_by_name("Valley").unwrap();
        for offset in 0..3 {
            let site_sq = (usize::from(sq) + offset) % NUM_SQUARES;
            state.sites[site_sq] = Some(Site::played(valley, 0, site_sq as u8));
        }
        let card = card_by_name("Field Laborers").unwrap();
        state.players[0].hand = vec![card; duplicates];
        let mut trace = Vec::new();
        apply_action_with::<true, _>(&mut state, 0, Action::CastMinion {
            hand_idx: 0, sq, region: Region::Surface,
        }, &registry, &mut trace).unwrap();
        prop_assert_eq!(state.players[0].hand.len(), duplicates - 1);
        let live: Vec<_> = state.units.iter().filter(|unit| unit.card == card).map(|unit| unit.id).collect();
        prop_assert_eq!(live.len(), 1);
        prop_assert!(state.players[0].cemetery.is_empty());

        deal_damage_to_unit_id(&mut state, live[0], 30);
        check_state_based_with::<true, _>(&mut state, &registry, &mut trace);
        prop_assert!(state.unit_index(live[0]).is_none());
        prop_assert_eq!(state.players[0].cemetery.as_slice(), &[card]);
        prop_assert_eq!(state.players[0].hand.len(), duplicates - 1);
    }
}
