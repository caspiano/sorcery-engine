// SPDX-License-Identifier: MPL-2.0
#![cfg(feature = "serde")]

use sorcery_engine::session::Player;
use sorcery_engine::{
    StaticScriptRegistry,
    actions::expand_actions_with,
    cards::card_by_name,
    ecs::{
        random_tape::{RandomTape, TapeMode},
        snapshot,
    },
    engine::{Action, DeckSpec, apply_action_with, create_game_with_first},
    state::Phase,
};
use std::collections::HashSet;

#[test]
fn seeded_legal_walks_preserve_identity_and_replay_across_reused_branches() {
    let registry = StaticScriptRegistry::build();
    let card = |s| card_by_name(s).unwrap();
    let deck = DeckSpec {
        avatar: card("Sorcerer"),
        atlas: ["Common Village", "Humble Village", "Rustic Village"]
            .into_iter()
            .cycle()
            .take(12)
            .map(card)
            .collect(),
        spellbook: [
            "Guards!",
            "Bosk Troll",
            "War Horse",
            "Wild Boars",
            "Common Sense",
        ]
        .into_iter()
        .cycle()
        .take(25)
        .map(card)
        .collect(),
        collection: vec![],
    };
    let start = |seed| create_game_with_first([deck.clone(), deck.clone()], seed, (seed % 2) as u8);
    let mut scratch = start(99);
    let mut trace = Vec::new();
    let mut choices = 0;
    let mut saw_token = false;
    for seed in 1..=8 {
        let mut game = start(seed);
        let mut selection = seed;
        for step in 0..40 {
            if game.phase == Phase::Over {
                break;
            }
            let seat = if step < 2 {
                step as u8
            } else {
                game.action_player()
            };
            scratch.clone_from(&game);
            let before = snapshot::capture(&game);
            assert_eq!(snapshot::capture(&scratch), before);
            let offers = expand_actions_with(&game, seat, &registry);
            assert_eq!(scratch.actions(Player::try_from(seat).unwrap()), offers);
            assert!(!offers.is_empty(), "seed {seed}, step {step}");
            let choice = if step < 2 {
                Action::KeepHand
            } else {
                assert!(
                    apply_action_with::<false, _>(
                        &mut scratch,
                        seat,
                        Action::KeepHand,
                        &registry,
                        &mut trace
                    )
                    .is_err()
                );
                assert_eq!(snapshot::capture(&scratch), before);
                selection = selection.wrapping_mul(1664525).wrapping_add(1013904223);
                choices += usize::from(offers.len() > 1);
                offers[selection as usize % offers.len()]
            };
            let mut replay = game.clone();
            let record = snapshot::attempt(&mut game, step, seat, choice, &registry);
            assert_eq!(
                record["result"]["variant"], "Advanced",
                "seed {seed}, step {step}: {choice:?}"
            );
            let tape = RandomTape::new(
                TapeMode::Verify,
                serde_json::from_value(record["random"].clone()).unwrap(),
            );
            let repeated =
                snapshot::attempt_with_tape(&mut replay, step, seat, choice, &registry, tape)
                    .unwrap();
            assert!(
                snapshot::first_difference(&record, &repeated).is_none(),
                "seed {seed}, step {step}"
            );
            scratch.apply(Player::try_from(seat).unwrap(), choice).unwrap();
            assert_eq!(snapshot::capture(&game), snapshot::capture(&scratch));
            // RB26.10 p. 7. Only the realm may contain tokens.
            saw_token |= game.units.iter().any(|unit| unit.card.def().is_token);
            for player in &game.players {
                for pile in [
                    player.hand.as_slice(),
                    &player.spellbook,
                    &player.atlas,
                    &player.cemetery,
                    &player.banished,
                    &player.collection,
                ] {
                    for card in pile {
                        assert!(!card.def().is_token, "seed {seed}, step {step}: {choice:?} left {card:?} outside the realm");
                    }
                }
            }
            let mut live = HashSet::new();
            for entity in game.realm.entities() {
                assert!(entity.id() != 0 && live.insert(entity.id()));
                assert!(entity.owner() < 2);
            }
        }
    }
    assert!(choices > 20);
    assert!(saw_token, "walks must exercise actual token generation");
}

// RB26.10 p. 16. The first seat plays its home site, the other chooses a pile.
#[test]
fn ordinary_start_matches_lean_in_both_seats() {
    use sorcery_engine::engine::DeckChoice;
    let registry = StaticScriptRegistry::build();
    let deck = DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: vec![card_by_name("Valley").unwrap(); 12],
        spellbook: vec![card_by_name("Bosk Troll").unwrap(); 12],
        collection: vec![],
    };
    for first in [0, 1] {
        let mut game = create_game_with_first([deck.clone(), deck.clone()], 17, first);
        let mut output = String::new();
        let apply = |state: &mut sorcery_engine::state::GameState, player, action| {
            apply_action_with::<false, _>(state, player, action, &registry, &mut Vec::new())
        };
        for seat in [0, 1] {
            apply(&mut game, seat, Action::KeepHand).unwrap();
        }
        for seat in [first, 1 - first] {
            let offers = expand_actions_with(&game, seat, &registry);
            let sq = game.avatar_of(seat).unwrap().sq;
            let home = Action::AvatarPlaySite { hand_idx: 0, sq };
            for action in [
                home,
                Action::AvatarPlaySite {
                    hand_idx: usize::MAX,
                    sq,
                },
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
                Action::DrawChoice {
                    deck: DeckChoice::Atlas,
                },
                Action::KeepHand,
                Action::EndTurn,
            ] {
                let mut branch = game.clone();
                let accepted = apply(&mut branch, seat, action).is_ok();
                if accepted {
                    assert_eq!(branch.phase, Phase::Main);
                } else {
                    assert_eq!(snapshot::capture(&branch), snapshot::capture(&game));
                }
                let p = &branch.players[seat as usize];
                output.push_str(&format!(
                    "{} {} {} {} {}\n",
                    offers.contains(&action),
                    accepted,
                    p.hand.len(),
                    p.atlas.len(),
                    p.spellbook.len()
                ));
            }
            if seat == first {
                apply(&mut game, seat, home).unwrap();
                apply(&mut game, seat, Action::EndTurn).unwrap();
            }
        }
        assert_eq!(output, include_str!("../verification/fixtures/start.txt"));
    }
}

#[test]
fn first_player_without_a_playable_site_never_gets_a_free_draw() {
    use sorcery_engine::engine::DeckChoice;
    let registry = StaticScriptRegistry::build();
    // A deliberately short deck exercises an empty set of opening placements.
    let deck = DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: vec![],
        spellbook: vec![card_by_name("Bosk Troll").unwrap(); 12],
        collection: vec![],
    };
    let mut game = create_game_with_first([deck.clone(), deck], 17, 0);
    for seat in [0, 1] {
        apply_action_with::<false, _>(
            &mut game,
            seat,
            Action::KeepHand,
            &registry,
            &mut Vec::new(),
        )
        .unwrap();
    }
    let offers = expand_actions_with(&game, 0, &registry);
    assert!(offers.contains(&Action::EndTurn));
    assert!(
        !offers
            .iter()
            .any(|a| matches!(a, Action::DrawChoice { .. }))
    );
    let before = snapshot::capture(&game);
    for deck in [DeckChoice::Spellbook, DeckChoice::Atlas] {
        assert!(
            apply_action_with::<false, _>(
                &mut game,
                0,
                Action::DrawChoice { deck },
                &registry,
                &mut Vec::new()
            )
            .is_err()
        );
        assert_eq!(snapshot::capture(&game), before);
    }
}

#[test]
fn reveal_turns_match_lean_for_both_seats() {
    use sorcery_engine::{
        effects::{HookKind, summon_token_at},
        grid::Region,
        state::Site,
    };

    let registry = StaticScriptRegistry::build();
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 20],
        collection: vec![],
    };
    let decode = |book: &str| {
        book.chars()
            .rev()
            .filter(|&c| c != '-')
            .map(|c| match c {
                'm' => card("Bosk Troll"),
                'z' => card("Zap!"),
                'a' => card("Sword and Shield"),
                _ => panic!("unrecognised fixture card {c}"),
            })
            .collect::<Vec<_>>()
    };
    let fixture = include_str!("../verification/fixtures/reveal.txt");
    let mut cases = HashSet::new();
    for row in fixture.lines() {
        let [ability, seat, book, reply, reveal, remaining, placement] = row
            .split_whitespace()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        assert!(cases.insert((ability, seat, book, reply)));
        let controller: u8 = seat.parse().unwrap();
        let (source, owner) = match ability {
            "mother" => ("Mother Nature", controller),
            "lilith" => ("Lilith", 1 - controller),
            _ => panic!("{row}"),
        };
        let active = 1 - owner;
        let mut state = create_game_with_first([deck(), deck()], 17, active);
        state.phase = Phase::Main;
        state.turn = 3;
        let home = state.avatar_of(active).unwrap().sq;
        state.sites[usize::from(home)] = Some(Site::played(card("Valley"), active, home));
        state.sites[7] = Some(Site::played(card("Valley"), controller, 7));
        summon_token_at(&mut state, source, controller, 7, Region::Surface).unwrap();
        let other = state.players[active as usize].spellbook.clone();
        let pile = &mut state.players[owner as usize].spellbook;
        pile.clear();
        pile.extend(decode(book));

        let mut trace = Vec::new();
        apply_action_with::<true, _>(&mut state, active, Action::EndTurn, &registry, &mut trace)
            .unwrap();
        let revealed: Vec<_> = trace
            .iter()
            .filter_map(|hit| match hit.hook_kind {
                HookKind::SearchReveal { source: actor } if actor == card(source) => Some(hit.card),
                _ => None,
            })
            .collect();
        assert_eq!(revealed, decode(reveal), "{row}");
        let choices = expand_actions_with(&state, controller, &registry);
        let offers: Vec<_> = choices
            .iter()
            .filter_map(|a| match a {
                Action::ChooseEntity { entity_id: source } => Some((source.is_some(), *a)),
                _ => None,
            })
            .collect();
        if reply == "-" {
            assert!(offers.is_empty(), "{row}");
        } else {
            assert_eq!(state.response_player(), Some(controller), "{row}");
            assert_eq!(offers.len(), 2, "{row}");
            assert_eq!(
                state.players[owner as usize].spellbook.as_slice(),
                decode(book),
                "{row}"
            );
            let action = offers
                .iter()
                .find(|(yes, _)| *yes == (reply == "yes"))
                .expect(row)
                .1;
            apply_action_with::<true, _>(&mut state, controller, action, &registry, &mut trace)
                .unwrap();
        }
        assert_eq!(state.players[active as usize].spellbook, other, "{row}");
        assert_eq!(
            state.players[owner as usize].spellbook.as_slice(),
            decode(remaining),
            "{row}"
        );
        let units: Vec<_> = state
            .units
            .iter()
            .filter(|u| !u.is_avatar && u.card != card(source))
            .collect();
        match units.as_slice() {
            [] => assert_eq!(placement, "-", "{row}"),
            [unit] => {
                assert_eq!(
                    (unit.card, unit.sq, unit.region),
                    (card("Bosk Troll"), 7, Region::Surface),
                    "{row}"
                );
                assert_eq!(
                    format!("m{}{}", unit.owner, unit.controller),
                    placement,
                    "{row}"
                );
            }
            _ => panic!("extra placements in {row}"),
        }
        assert!(!state.has_pending_response(), "{row}");
    }
    assert_eq!(cases.len(), 186);
}

// RB26.10 p. 7. Token exclusion also applies to partial simulation decks.
#[test]
fn setup_rejects_printed_tokens_and_invalid_references_before_reading_marks() {
    use sorcery_engine::{cards::CardId, generated_cards::CARDS};

    let card = |name| card_by_name(name).unwrap();
    let mut deck = DeckSpec {
        avatar: card("Druid"),
        atlas: vec![card("Pond")],
        spellbook: vec![card("Four Fat Frogs")],
        collection: vec![],
    };
    deck.validate_setup().unwrap();
    for def in CARDS.iter().filter(|def| def.is_token) {
        deck.collection = vec![CardId(def.id)];
        assert!(deck.validate_setup().is_err(), "{}", def.name);
    }
    deck.collection.clear();
    deck.spellbook.push(CardId(u16::MAX));
    assert!(deck.validate_setup().is_err());
    deck.spellbook.pop();
    deck.spellbook.push(card("Treasure Map"));
    assert_eq!(deck.validate_setup(), deck.validate_marks());
    assert!(deck.validate_setup().is_err());
}
